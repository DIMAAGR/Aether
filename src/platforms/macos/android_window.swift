// One host window per authenticated display stream. The Android process
// supplies every pixel. AppKit and Metal own presentation only.
import AppKit
import Metal
import QuartzCore


@MainActor
private final class AndroidContent: NSView {
    override var acceptsFirstResponder: Bool { true }
    var deliver: ((UInt64) -> Void)?
    private var keys = [UInt16: UInt64]()
    #if AETHER_DRAWABLE_EVIDENCE
    // Automated captures must not forward unrelated typing from the host.
    // Only the synchronous event sent by this window's fixture is admitted.
    weak var scriptedEvent: NSEvent?
    #endif
    private func accepts(_ event: NSEvent) -> Bool {
        #if AETHER_DRAWABLE_EVIDENCE
        return event === scriptedEvent
        #else
        return true
        #endif
    }
    // Editing shortcuts stay in the focused Android environment. Never
    // synchronize the system pasteboard implicitly.
    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        guard accepts(event), window?.isKeyWindow == true, window?.firstResponder === self,
              event.type == .keyDown,
              event.modifierFlags.intersection([.command,.control,.shift,.option]) == .command,
              let key = event.charactersIgnoringModifiers?.lowercased(),
              ["a","c","v","x"].contains(key), let scalar = key.utf8.first else {
            return super.performKeyEquivalent(with: event)
        }
        if !event.isARepeat {
            let chord = UInt64(scalar) | (2 << 16)
            deliver?((4 << 32) | chord)
            deliver?((5 << 32) | chord)
        }
        return true
    }
    override func keyDown(with event: NSEvent) {
        guard accepts(event) else { return }

        if event.modifierFlags.contains(.command), performKeyEquivalent(with: event) { return }
        guard window?.isKeyWindow == true, !event.isARepeat, keys[event.keyCode] == nil,
              event.modifierFlags.intersection([.command,.control,.option]).isEmpty else { return }
        let text = event.characters ?? ""
        let key: UInt64
        if text.unicodeScalars.count == 1, let scalar = text.unicodeScalars.first {
            key = UInt64(scalar.value)
        } else if text.isEmpty && event.keyCode == 39 {
            key = 39
        } else { return }
        guard key <= 127 || (0xf700...0xf703).contains(key) else { return }
        let bits = key | (event.modifierFlags.contains(.shift) ? 1 << 16 : 0)
        keys[event.keyCode] = bits
        deliver?((4 << 32) | bits)
    }
    override func keyUp(with event: NSEvent) {
        guard accepts(event) else { return }

        if let bits = keys.removeValue(forKey: event.keyCode) { deliver?((5 << 32) | bits) }
    }
    private var dragging = false
    private var position: UInt64 = 0

    override func mouseDown(with event: NSEvent) {
        guard accepts(event) else { return }

        guard window?.isKeyWindow == true, !dragging else { return }
        dragging = true
        emit(0, event)
    }
    override func mouseDragged(with event: NSEvent) {
        guard accepts(event) else { return }
        if dragging { emit(2, event) }
    }
    override func mouseUp(with event: NSEvent) {
        guard accepts(event) else { return }

        if dragging { emit(1, event); dragging = false }
    }
    func cancel() {
        for bits in keys.values { deliver?((5 << 32) | bits) }
        keys.removeAll()
        if dragging { deliver?((3 << 32) | position); dragging = false }
    }
    private func emit(_ action: UInt64, _ event: NSEvent) {
        guard bounds.width > 0, bounds.height > 0 else { cancel(); return }
        let at = convert(event.locationInWindow, from: nil)
        let x = UInt64(max(0, min(65535, at.x * 65536 / bounds.width)))
        let y = UInt64(max(0, min(65535, (bounds.height - at.y) * 65536 / bounds.height)))
        position = (y << 16) | x
        deliver?((action << 32) | position)
    }
}

#if AETHER_DRAWABLE_EVIDENCE || AETHER_KEY_SEQUENCE || AETHER_PAIR
extension NSWindow {
    func sendFixtureEvent(_ event: NSEvent, shortcut: Bool = false) {
        #if AETHER_DRAWABLE_EVIDENCE
        guard event.windowNumber == windowNumber, let view = contentView as? AndroidContent else { return }
        view.scriptedEvent = event
        defer { view.scriptedEvent = nil }
        #endif
        if shortcut { _ = performKeyEquivalent(with: event) }
        else { sendEvent(event) }
    }
}
#endif

@main
@MainActor
final class AndroidWindow: NSObject, NSWindowDelegate {
    private let channel = Int32(CommandLine.arguments[1])!
    private let producer = UInt32(CommandLine.arguments[2])!
    private let hold = Int(CommandLine.arguments[4])!
    private var window: NSWindow?
    private var layer: CAMetalLayer?
    private var renderer: MTLComputePipelineState?
    private var queue: MTLCommandQueue?
    private var source: DispatchSourceRead?
    private var last: Int64 = 0
    private var pending: Int64?
    private var retained: MTLBuffer?
    private var panel: MTLBuffer?
    private var geometry = SIMD4<Float>.zero
    private var dimensions = SIMD2<Int32>.zero
    private var panelSequence: Int64 = 1 << 62
    private var retryLink: CADisplayLink?
    private var remaining = 0

    @objc private func retryFrame() {
        retryLink?.invalidate()
        retryLink = nil
        guard let frame = retained, let number = pending, !ending else { return }
        draw(frame, number, attempts: remaining)
    }

    private func deferFrame(_ attempts: Int) {
        guard !ending, let view = window?.contentView else { return }
        remaining = attempts
        let link = view.displayLink(target: self, selector: #selector(retryFrame))
        retryLink = link
        link.add(to: .main, forMode: .common)
    }
    private var ending = false
    private var closing = false
    private var receivedAt = 0.0
    private var mapTotal = 0.0
    #if AETHER_DRAWABLE_EVIDENCE
    private let evidence = DrawableEvidence()
    #endif
    private var presentTotal = 0.0
    private var displayed = 0
    private let width = 1200, height = 2667

    static func main() {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        app.finishLaunching()
        let owner = AndroidWindow()
        owner.observe()
        withExtendedLifetime(owner) { app.run() }
    }

    private func observe() {
        signal(SIGPIPE, SIG_IGN)
        let input = DispatchSource.makeReadSource(fileDescriptor: channel, queue: .main)
        input.setEventHandler { [weak self] in self?.receive() }
        source = input
        input.resume()
        DispatchQueue.main.asyncAfter(deadline: .now() + 20) { [weak self] in
            if let self, last == 0 { finish(false) }
        }
    }

    private func prepare() -> Bool {
        guard let gpu = MTLCreateSystemDefaultDevice(), let commands = gpu.makeCommandQueue() else { return false }
        queue = commands
        // Android CPU Canvas supplies RGBX. Do not treat padding as alpha.
        // Read the producer's shared allocation directly, with no image
        // provider, CPU pixel conversion, or intermediate texture.
        let source = """
        #include <metal_stdlib>
        using namespace metal;
        kernel void present_rgbx(device const uchar4 *pixels [[buffer(0)]],
                                 device const uchar4 *panel [[buffer(1)]],
                                 constant float4 &pose [[buffer(2)]],
                                 constant int2 &size [[buffer(3)]],
                                 texture2d<float, access::write> target [[texture(0)]],
                                 uint2 index [[thread_position_in_grid]]) {
            if (index.x >= 1200 || index.y >= 2667) return;
            float3 rgb = float3(pixels[index.y * 1200 + index.x].rgb) / 255.0f;
            if (pose.w > 0) {
                float2 display = (float2(index) + 0.5f) * float2(1080.0f/1200,2400.0f/2667);
                int2 p = int2(floor((display - pose.xy) / pose.z));
                if (all(p >= int2(0)) && all(p < size)) {
                    float4 rgba = float4(panel[p.y * ((size.x+3)&~3) + p.x]) / 255.0f;
                    rgb = rgba.rgb * pose.w + rgb * (1.0f - rgba.a * pose.w);
                }
            }
            target.write(float4(rgb, 1.0f), index);
        }
        """
        do {
            let library = try gpu.makeLibrary(source: source, options: nil)
            guard let kernel = library.makeFunction(name: "present_rgbx") else { return false }
            renderer = try gpu.makeComputePipelineState(function: kernel)
        } catch { print(error); return false }
        let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 300, height: 667),
                         styleMask: [.titled,.closable,.resizable,.miniaturizable], backing: .buffered, defer: false)
        w.isReleasedWhenClosed = false
        w.title = "Aether · " + CommandLine.arguments[3] + " (APK)"
        #if AETHER_KEY_SEQUENCE || AETHER_DRAWABLE_EVIDENCE
        w.title = "AUTOMÁTICO · NÃO CLICAR · " + CommandLine.arguments[3]
        #endif
        w.contentAspectRatio = NSSize(width: width, height: height)
        w.delegate = self
        let output = CAMetalLayer()
        output.device = gpu
        output.pixelFormat = .bgra8Unorm
        output.colorspace = CGColorSpace(name: CGColorSpace.sRGB)
        output.framebufferOnly = false
        output.isOpaque = true
        output.drawableSize = CGSize(width: width,height: height)
        let view = AndroidContent(frame: w.contentLayoutRect)
        w.contentView = view
        view.deliver = { [weak self] message in
            guard let self, !ending, !closing, last > 0 else { return }
            var packet = (message | (1 << 63)).littleEndian
            if write(channel, &packet, 8) != 8 { finish(false) }
        }
        w.makeFirstResponder(view)
        view.wantsLayer = true
        guard let backing = view.layer else { return false }
        output.frame = view.bounds
        output.autoresizingMask = [.layerWidthSizable, .layerHeightSizable]
        backing.addSublayer(output)
        window = w
        layer = output
        w.center()
        #if AETHER_PAIR
        let other = CommandLine.arguments[5] == "B"
        w.title = "AUTOMÁTICO · NÃO CLICAR · " + (other ? "B" : "A")
        w.setFrameOrigin(NSPoint(x: w.frame.minX + (other ? 180 : -180), y: w.frame.minY))
        #endif
        w.makeKeyAndOrderFront(nil)
        w.level = .floating
        w.orderFrontRegardless()
        NSApp.activate(ignoringOtherApps: true)
        w.displayIfNeeded()
        CATransaction.flush()
        print("window=\(w.windowNumber) source=APK RGBX=1200x2667")
        fflush(stdout)
        return true
    }

    private func receive() {
        if ending { return }
        var number: Int64 = 0
        var meta = AetherPanel()
        let fd = aether_packet(channel, producer, &number, &meta)
        guard fd >= 0 || fd == -3 else { finish(closing && fd == -2); return }
        defer { if fd >= 0 { close(fd) } }
        receivedAt = CACurrentMediaTime()
        if number >= 1 << 62 {
            guard CommandLine.arguments[3] == "Input", pending == nil,
                  number == panelSequence + 1, let base = retained, last > 0 else { finish(false); return }
            if fd == -3 && meta.alpha == 0 {
                panel = nil
                dimensions = .zero
                geometry = .zero
            } else {
                guard abs(meta.x) <= 16384, abs(meta.y) <= 16384,
                      (0.5...1).contains(meta.scale), meta.alpha > 0, meta.alpha <= 1 else { finish(false); return }
                if fd >= 0 {
                    dimensions = SIMD2(meta.width, meta.height)
                    panel = mapPixels(fd, bytes: Int(((meta.width + 3) & ~3) * meta.height * 4))
                }
                guard panel != nil else { finish(false); return }
                geometry = SIMD4(meta.x, meta.y, meta.scale, meta.alpha)
            }
            panelSequence = number
            pending = number
            draw(base, number, attempts: 8)
            return
        }
        if window == nil {
            let start = CACurrentMediaTime()
            guard prepare() else { finish(false); return }
            print("window_prepare_ms=\((CACurrentMediaTime() - start) * 1000)")
        }
        let start = CACurrentMediaTime()
        guard number > last, pending == nil, let frame = mapPixels(fd, bytes: width * height * 4) else {
            finish(false); return
        }
        mapTotal += CACurrentMediaTime() - start
        pending = number
        retained = frame
        draw(frame, number, attempts: 8)
    }

    // Each read-only mapping lives through its last Metal command.
    private func mapPixels(_ fd: Int32, bytes: Int) -> MTLBuffer? {
        let count = (bytes + 16383) & ~16383
        guard let gpu = queue?.device,
              let mapping = mmap(nil, count, PROT_READ, MAP_SHARED, fd, 0), mapping != MAP_FAILED else { return nil }
        guard let buffer = gpu.makeBuffer(bytesNoCopy: mapping, length: count, options: .storageModeShared,
                            deallocator: { address, length in munmap(address, length) }) else {
            munmap(mapping, count)
            return nil
        }
        return buffer
    }

    private func draw(_ frame: MTLBuffer, _ current: Int64, attempts: Int) {
        guard !ending, pending == current, let layer, let renderer,
              let command = queue?.makeCommandBuffer(),
              let drawable = layer.nextDrawable() else { finish(false); return }
        guard let encoder = command.makeComputeCommandEncoder(),
              drawable.texture.width == width, drawable.texture.height == height else { finish(false); return }
        encoder.setComputePipelineState(renderer)
        encoder.setBuffer(frame, offset: 0, index: 0)
        encoder.setBuffer(panel ?? frame, offset: 0, index: 1)
        encoder.setBytes(&geometry, length: 16, index: 2)
        encoder.setBytes(&dimensions, length: 8, index: 3)
        encoder.setTexture(drawable.texture, index: 0)
        encoder.dispatchThreads(MTLSize(width: width, height: height, depth: 1),
                                threadsPerThreadgroup: MTLSize(width: renderer.threadExecutionWidth, height: 4, depth: 1))
        encoder.endEncoding()
        #if AETHER_DRAWABLE_EVIDENCE
        guard evidence.encode(command, drawable.texture) else { finish(false); return }
        #endif
        drawable.addPresentedHandler { [weak self] result in
            let when = result.presentedTime
            DispatchQueue.main.async {
                if when == 0 && attempts > 1 {
                    print("drawable dropped frame=\(current)")
                    self?.deferFrame(attempts - 1)
                } else {
                    self?.presented(current, when)
                }
            }
        }
        command.addCompletedHandler { [weak self] result in
            if result.status == .error { print(String(describing: result.error)); DispatchQueue.main.async { self?.finish(false) } }
        }
        command.present(drawable)
        command.commit()
    }

    private func presented(_ number: Int64, _ when: TimeInterval) {
        if ending { return }
        guard when > 0, pending == number else { print("drawable time=\(when) pending=\(String(describing:pending))"); finish(false); return }
        var receipt = number.littleEndian
        guard write(channel, &receipt, 8) == 8 else { finish(false); return }
        #if AETHER_DRAWABLE_EVIDENCE
        evidence.confirm(number)
        if number >= 1 << 62 && geometry.w > 0 && !capturedPanel {
            evidence.panelDelta(geometry, dimensions)
            evidence.save("panel")
            capturedPanel = true
        }
        if last == 0, let window { exerciseLayout(window) }
        #if AETHER_PAIR
        if last == 0 && CommandLine.arguments[5] == "A" {
            DispatchQueue.main.asyncAfter(deadline: .now() + 2.5) { [weak self] in self?.evidence.save("before") }
        }
        #endif
        #endif
        if number >= 1 << 62 {
            print("panel receipt=\(number - (1 << 62)) alpha=\(geometry.w) time=\(when)")
            pending = nil
            return
        }
        displayed += 1
        let presentation = when - receivedAt
        if displayed == 1 { print("first_frame_ms=\(presentation * 1000)") }
        presentTotal += presentation
        print("presented=\(number) time=\(when)")
        fflush(stdout)
        #if AETHER_KEY_SEQUENCE
        if last == 0, let window { exerciseKeys(window) }
        #endif
        #if AETHER_PAIR
        if last == 0, let window { exercisePair(window, other: CommandLine.arguments[5] == "B") }
        #endif
        if last == 0 && hold > 0 {
            DispatchQueue.main.asyncAfter(deadline: .now() + .seconds(hold)) { [weak self] in self?.window?.performClose(nil) }
        }
        last = number
        pending = nil
        if CommandLine.arguments[3] != "Input" { retained = nil }
    }

    #if AETHER_DRAWABLE_EVIDENCE
    private var capturedPanel = false
    #endif

    func windowDidBecomeKey(_ notification: Notification) {
        if let view = window?.contentView { window?.makeFirstResponder(view) }
        print("window focus acquired")
    }
    func windowDidResignKey(_ notification: Notification) { (window?.contentView as? AndroidContent)?.cancel() }
    func windowShouldClose(_ sender: NSWindow) -> Bool {
        // Stop accepting input, but keep presenting until WMS withdraws
        // the channel. Otherwise a blocked Canvas can never process finish.
        guard !closing, !ending else { return false }
        guard last > 0 else { finish(false); return false }
        (sender.contentView as? AndroidContent)?.cancel()
        #if AETHER_DRAWABLE_EVIDENCE
        evidence.save("close")
        #endif
        closing = true
        var close = (Int64.min | (9 << 32)).littleEndian
        guard write(channel, &close, 8) == 8 else { finish(false); return false }
        DispatchQueue.main.asyncAfter(deadline: .now() + 6) { [weak self] in self?.finish(false) }
        return false
    }

    func windowWillClose(_ notification: Notification) { finish(false) }

    private func finish(_ ok: Bool, line: Int = #line) {
        if ending { return }
        ending = true
        retryLink?.invalidate()
        retryLink = nil
        source?.cancel()
        window?.delegate = nil
        window?.orderOut(nil)
        layer?.removeFromSuperlayer()
        window?.close()
        window = nil
        layer = nil
        renderer = nil
        retained = nil
        queue = nil
        close(channel)
        if displayed > 0 {
            print("displayed=\(displayed) mean_map_ms=\(mapTotal * 1000 / Double(displayed + (pending == nil ? 0 : 1))) mean_receipt_to_display_ms=\(presentTotal * 1000 / Double(displayed))")
        }
        print(ok ? "revoked" : "presentation failed or revoked at \(line)")
        fflush(stdout)
        exit(ok ? 0 : 1)
    }
}
