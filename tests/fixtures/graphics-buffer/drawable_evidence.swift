// Lab only. Observe the actual Metal target, never the desktop or user windows.
// Ping-pong keeps the last acknowledged drawable intact if a later one drops.
import AppKit
import Metal

@MainActor
final class DrawableEvidence {
    private var buffers: [MTLBuffer] = []
    private var next = 0
    private var last: Int64?
    private var width = 1200, height = 2667
    private let pitch = 4864

    func encode(_ command: MTLCommandBuffer, _ target: MTLTexture) -> Bool {
        if width != target.width || height != target.height {
            guard target.width <= 1200, target.height <= 2667 else { return false }
            width = target.width
            height = target.height
            buffers.removeAll()
            next = 0
        }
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

    // The first panel-only presentation must change the retained base
    // inside the Canvas rectangle and leave every outside pixel intact.
    func panelDelta(_ pose: SIMD4<Float>, _ size: SIMD2<Int32>) {
        let before = buffers[next].contents()
        let after = buffers[1 - next].contents()
        let x0 = max(0, Int(floor(pose.x)))
        let y0 = max(0, Int(floor(pose.y)))
        let x1 = min(width, Int(ceil(pose.x + Float(size.x) * pose.z)))
        let y1 = min(height, Int(ceil(pose.y + Float(size.y) * pose.z)))
        guard x1 > x0 && y1 > y0 else { return }
        var changed = 0
        for y in 0..<height {
            let a = before.advanced(by: y * pitch)
            let b = after.advanced(by: y * pitch)
            if memcmp(a, b, width * 4) == 0 { continue }
            guard y >= y0 && y < y1, memcmp(a, b, x0 * 4) == 0,
                  memcmp(a.advanced(by: x1 * 4), b.advanced(by: x1 * 4), (width - x1) * 4) == 0 else {
                print("panel changed outside bounds")
                return
            }
            for i in x0..<x1 where memcmp(a.advanced(by: i * 4), b.advanced(by: i * 4), 4) != 0 {
                changed += 1
            }
        }
        print("panel changed=\(changed) outside=0 bounds=\(x0),\(y0),\(x1),\(y1)")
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

// Advance only from a confirmed drawable or a focus transition. No timer
// stands in for a receipt. Timers below describe the user's physical motion.
@MainActor
final class LayoutProbe {
    private enum Phase { case initial, live, square, landscape, portrait, drag, done, interrupted }
    private var phase = Phase.initial
    private var step = 0
    private var secondScroll = false

    func advance(_ window: NSWindow, size: SIMD2<Int>, full: SIMD2<Int>) {
        guard window.isVisible else { return }
        guard window.isKeyWindow else {
            switch phase {
            case .initial, .live, .square, .landscape, .portrait: recoverFocus(window)
            default: break
            }
            return
        }
        func canvas(_ width: CGFloat, _ height: CGFloat) -> SIMD2<Int>? {
            PresentationArea.canvas(for: CGRect(x: 0, y: 0, width: width, height: height), full: full)
        }
        switch phase {
        case .initial where size == canvas(300, 480):
            phase = .live
            print("layout live begin")
            resize(window)
        case .live:
            if !scheduled { resize(window) }
        case .square where size == canvas(480, 480):
            phase = .landscape
            // Keep a pointer down through a real resize. The delegate must
            // cancel it before the geometry change goes to the producer.
            guard let view = window.contentView else { return }
            let at = view.convert(NSPoint(x: view.bounds.midX, y: view.bounds.midY), to: nil)
            guard let down = NSEvent.mouseEvent(with: .leftMouseDown, location: at, modifierFlags: [],
                timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                context: nil, eventNumber: 1, clickCount: 1, pressure: 1) else { return }
            window.sendFixtureEvent(down)
            window.setContentSize(NSSize(width: 720, height: 450))
        case .landscape where size == canvas(720, 450):
            phase = .portrait
            window.setContentSize(NSSize(width: 252, height: 560))
        case .portrait where size == full:
            phase = .drag
            drag(window, step: 0)
        default: break
        }
    }

    private var requestedFocus = false
    private func recoverFocus(_ window: NSWindow) {
        guard !requestedFocus, window.isVisible else { return }
        requestedFocus = true
        NSApp.activate(ignoringOtherApps: true)
        window.makeKeyAndOrderFront(nil)
    }

    private var scheduled = false
    private func resize(_ window: NSWindow) {
        guard phase == .live, window.isKeyWindow, !scheduled else { return }
        scheduled = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { [weak self, weak window] in
            guard let self, let window, let view = window.contentView else { return }
            scheduled = false
            guard window.isKeyWindow else {
                // Resume via the key-window delegate, only before any pointer down.
                recoverFocus(window)
                print("layout live paused step=\(step)")
                return
            }
            let index = step
            step += 1
            if index == 20 { phase = .square }
            window.setContentSize(NSSize(width: 320 + 8 * index, height: 480))
            if index == 20 {
                print("layout live end")
                print("layout resized=\(view.bounds.size)")
            } else {
                resize(window)
            }
        }
    }

    private func drag(_ window: NSWindow, step: Int) {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.08) { [weak self, weak window] in
            guard let self, let window, let view = window.contentView, phase == .drag else { return }
            guard window.isKeyWindow, NSApp.isActive else {
                // A submitted gesture is cancelled by the real window delegate.
                // Only a gesture that never started can be attempted on refocus.
                phase = step == 0 ? .portrait : .interrupted
                if step == 0 { recoverFocus(window) }
                print("layout drag withheld without focus step=\(step)")
                return
            }
            // Two explicit drags must cover the list without relying on
            // frame-rate-dependent fling velocity. Stop below the header.
            let at = view.convert(NSPoint(x: view.bounds.midX,
                             y: view.bounds.height * (0.22 + CGFloat(min(step, 10)) * 0.064)), to: nil)
            let kind: NSEvent.EventType = step == 0 ? .leftMouseDown : step == 12 ? .leftMouseUp : .leftMouseDragged
            guard let event = NSEvent.mouseEvent(with: kind, location: at, modifierFlags: [],
                    timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                    context: nil, eventNumber: step + 1, clickCount: 1, pressure: 1) else { return }
            window.sendFixtureEvent(event)
            if step < 12 {
                drag(window, step: step + 1)
            } else if !secondScroll {
                secondScroll = true
                drag(window, step: 0)
            } else {
                phase = .done
                print("layout scroll complete")
            }
        }
    }
}

// Exercise the same delegate call as the macOS close button, while the first
// buffer is owned by the presenter and Metal has not acknowledged it yet.
@MainActor
func exerciseBeforePresentation(_ window: NSWindow) {
    if CommandLine.arguments[3] == "Layout" {
        window.setContentSize(NSSize(width: 270, height: 480))
        window.setContentSize(NSSize(width: 300, height: 480))
        print("layout initial resize queued")
        return
    }
    guard ProcessInfo.processInfo.environment["AETHER_LAB_EARLY_CLOSE"] == "1",
          CommandLine.arguments[3] == "Hello" else { return }
    for _ in 0..<2 {
        print("fixture early close request")
        window.performClose(nil)
    }
}
