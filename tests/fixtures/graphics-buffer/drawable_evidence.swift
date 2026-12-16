// Lab only. Observe the actual Metal target, never the desktop or user windows.
// Ping-pong keeps the last acknowledged drawable intact if a later one drops.
import AppKit
import Metal

@MainActor
final class DrawableEvidence {
    private var buffers: [MTLBuffer] = []
    private var next = 0
    private var last: Int64?
    private let width = 1200, height = 2667
    private let pitch = 4864

    func encode(_ command: MTLCommandBuffer, _ target: MTLTexture) -> Bool {
        if buffers.isEmpty {
            for _ in 0..<2 {
                guard let b = target.device.makeBuffer(length: pitch * height, options: .storageModeShared)
                    else { return false }
                buffers.append(b)
            }
        }
        guard target.pixelFormat == .bgra8Unorm, let copy = command.makeBlitCommandEncoder() else { return false }
        copy.copy(from: target, sourceSlice: 0, sourceLevel: 0,
                  sourceOrigin: MTLOrigin(x: 0, y: 0, z: 0),
                  sourceSize: MTLSize(width: width, height: height, depth: 1),
                  to: buffers[next], destinationOffset: 0,
                  destinationBytesPerRow: pitch, destinationBytesPerImage: pitch * height)
        copy.endEncoding()
        return true
    }

    func confirm(_ frame: Int64) {
        next = 1 - next
        let first = last == nil
        last = frame
        if first { save("first") }
    }

    func save(_ label: String) {
        guard let frame = last else { return }
        let data = Data(bytes: buffers[1 - next].contents(), count: pitch * height)
        let flags = CGBitmapInfo.byteOrder32Little.union(CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedFirst.rawValue))
        guard let provider = CGDataProvider(data: data as CFData),
              let image = CGImage(width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32,
                                  bytesPerRow: pitch, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                  bitmapInfo: flags, provider: provider, decode: nil, shouldInterpolate: false,
                                  intent: .defaultIntent),
              let png = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:]) else { return }
        let file = URL(fileURLWithPath: CommandLine.arguments[0]).deletingLastPathComponent()
            .appendingPathComponent("drawable-\(label).png")
        do {
            try png.write(to: file, options: .withoutOverwriting)
            print("drawable evidence=\(label) frame=\(frame)")
            fflush(stdout)
        } catch { print("evidence failed: \(error)") }
    }
}

// Real window coordinates after resize. Keep title and scroll region separate.
@MainActor
func exerciseLayout(_ window: NSWindow) {
    guard CommandLine.arguments[3] == "Layout", let view = window.contentView else { return }
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
        let old = view.bounds.size
        window.setContentSize(NSSize(width: 252, height: 560))
        window.displayIfNeeded()
        guard old != view.bounds.size else { return }
        print("layout resized=\(view.bounds.size)")
    }
    for step in 0...12 {
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.2 + Double(step) * 0.08) {
            guard window.isKeyWindow else { return }
            let at = view.convert(NSPoint(x: view.bounds.midX,
                             y: view.bounds.height * (0.22 + CGFloat(min(step, 10)) * 0.052)), to: nil)
            let kind: NSEvent.EventType = step == 0 ? .leftMouseDown : step == 12 ? .leftMouseUp : .leftMouseDragged
            guard let event = NSEvent.mouseEvent(with: kind, location: at, modifierFlags: [],
                    timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                    context: nil, eventNumber: step + 1, clickCount: 1, pressure: 1) else { return }
            window.sendFixtureEvent(event)
        }
    }
}
