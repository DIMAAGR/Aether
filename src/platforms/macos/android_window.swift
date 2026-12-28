// One host window per authenticated display stream. The Android process
// supplies every pixel. AppKit and Metal own presentation only.
import AppKit
import Carbon.HIToolbox
import Metal
import QuartzCore
import UniformTypeIdentifiers


// Only absolute web addresses with an unambiguous DNS authority may leave
// the hosted session. Never pass guest strings to a command interpreter.
enum WebHandoff {
    static func destination(_ text: String) -> URL? {
        guard text.utf8.count <= 4095,
              text.utf8.allSatisfy({ (33...126).contains($0) && $0 != 92 }),
              let parts = URLComponents(string: text),
              let scheme = parts.scheme?.lowercased(), ["http", "https"].contains(scheme),
              parts.user == nil, parts.password == nil, parts.port == nil,
              let host = parts.host, host.count <= 253,
              text.lowercased().hasPrefix(scheme + "://"),
              text.dropFirst(scheme.count + 3).prefix(while: { !"/?#".contains($0) }) == host,
              let url = parts.url, url.host == host else { return nil }
        let labels = host.split(separator: ".", omittingEmptySubsequences: false)
        guard labels.count > 1, let suffix = labels.last,
              suffix.count >= 2, suffix.allSatisfy({ $0.isLetter }),
              !["local", "localhost", "internal"].contains(suffix.lowercased()),
              labels.allSatisfy({ label in
                  (1...63).contains(label.count) && label.first != "-" && label.last != "-" &&
                      label.allSatisfy { $0.isLetter || $0.isNumber || $0 == "-" }
              }) else { return nil }
        return url
    }
}

/// Files that a program of the Mac opens to show, never to run.
enum ShownFile {
    static func allowed(_ type: UTType) -> Bool {
        let runs: [UTType] = [.svg, .script, .sourceCode, .executable] + [UTType("com.adobe.postscript")].compactMap { $0 }
        return [.image, .audiovisualContent, .pdf, .plainText].contains { type.conforms(to: $0) }
            && !runs.contains { type.conforms(to: $0) }
    }
}

// AppKit delivers points. Map the presented aspect-fit rectangle to the
// display's Q16 coordinates independently of backing pixel density.
struct PresentationArea {
    let rect: CGRect

    init?(bounds: CGRect, size: CGSize) {
        guard bounds.width > 0, bounds.height > 0, size.width > 0, size.height > 0 else { return nil }
        let ratio = min(bounds.width / size.width, bounds.height / size.height)
        let width = size.width * ratio, height = size.height * ratio
        rect = CGRect(x: bounds.midX - width / 2, y: bounds.midY - height / 2,
                      width: width, height: height)
    }

    // The host window is in points, regardless of the monitor's backing scale.
    // Beyond the session budget the extra space is outside the input area.
    static func parseDesktop(_ value: String?) -> (extent: SIMD2<Int>, scale: CGFloat)? {
        guard let fields = value?.split(separator: "x", omittingEmptySubsequences: false),
              fields.count == 3, let w = Int(fields[0]), let h = Int(fields[1]),
              let scale = Int(fields[2]), (1...2).contains(scale),
              [w, h].allSatisfy({ (240...4096).contains($0) && $0.isMultiple(of: scale) })
        else { return nil }
        return (SIMD2(w, h), CGFloat(scale))
    }
    private static let profile = parseDesktop(ProcessInfo.processInfo.environment["AETHER_DESKTOP_WINDOW"])
    static let desktopExtent = profile?.extent
    static let desktopScale = profile?.scale ?? 2
    /// The first size in points, which the Core computes for both ends.
    static let opening: CGSize = {
        let fields = (ProcessInfo.processInfo.environment["AETHER_WINDOW_OPENS"] ?? "")
            .split(separator: "x", omittingEmptySubsequences: false).map { Int($0) ?? 0 }
        guard fields.count == 2, fields.allSatisfy({ (240...4096).contains($0) })
        else { return CGSize(width: 300, height: 667) }
        return CGSize(width: fields[0], height: fields[1])
    }()
    // The driver admits up to 4096 pixels on each axis. Keep the same
    // number of dp per point by changing density with the sampling factor.
    static func sampling(screen: CGSize, content: CGSize, initial: CGFloat = desktopScale) -> CGFloat {
        let largest = max(screen.width, screen.height, content.width, content.height)
        return largest * initial > 4096 ? 1 : initial
    }

    static func desktopCanvas(_ bounds: CGRect, limit: SIMD2<Int>, scale: CGFloat = desktopScale) -> SIMD2<Int>? {
        guard bounds.width > 0, bounds.height > 0, bounds.width.isFinite, bounds.height.isFinite else { return nil }
        func pixels(_ points: CGFloat, _ limit: Int) -> Int {
            max(240, Int(min(CGFloat(limit), points * scale).rounded()))
        }
        return SIMD2(pixels(bounds.width, limit.x), pixels(bounds.height, limit.y))
    }

    static func desktopRect(_ bounds: CGRect, _ pixels: CGSize, scale: CGFloat = desktopScale) -> CGRect {
        let w = pixels.width / scale, h = pixels.height / scale
        return CGRect(x: max(bounds.minX, bounds.midX - w / 2),
                      y: min(bounds.maxY - h, bounds.midY - h / 2), width: w, height: h)
    }

    static func desktopLayout(_ layer: CALayer, in bounds: CGRect, pixels: CGSize,
                              scale: CGFloat = desktopScale, waiting: Bool = false) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        layer.contentsScale = scale
        layer.contentsGravity = .topLeft
        var rect = desktopRect(bounds, pixels, scale: scale)
        if waiting {
            rect.origin = CGPoint(x: bounds.minX, y: bounds.maxY - rect.height)
        }
        layer.frame = rect
        CATransaction.commit()
    }

    // Legacy fixed-display captures and measurement sessions only.
    static func canvas(for bounds: CGRect, full: SIMD2<Int>) -> SIMD2<Int>? {
        guard bounds.width > 0, bounds.height > 0, bounds.width.isFinite, bounds.height.isFinite else { return nil }
        let aspect = bounds.width / max(1, bounds.height)
        // Remain inside the app's whole extent, the first frame's (AET-170).
        // Round to ten Canvas pixels so a compatibility scale stays integral.
        func bounded(_ value: CGFloat, _ limit: Int) -> Int {
            max(240, min(limit, Int((min(value, CGFloat(limit)) / 10).rounded()) * 10))
        }
        return SIMD2(bounded(CGFloat(full.y) * aspect, full.x), bounded(CGFloat(full.x) / aspect, full.y))
    }

    // Fill the live viewport using the last confirmed drawable. No CPU
    // readback or second texture. Keep input disabled until aspect-fit
    // and its corresponding Android geometry are restored together.
    static func layout(_ layer: CALayer, in bounds: CGRect, waiting: Bool) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        layer.frame = bounds
        layer.contentsGravity = waiting ? .resizeAspectFill : .resizeAspect
        CATransaction.commit()
    }

    /// The shape of a video with the area of a window, inside the screen.
    static func shape(_ video: CGSize, area: CGSize, least: CGSize, room: CGSize) -> CGSize {
        let ratio = video.width / video.height
        var width = (area.width * area.height * ratio).squareRoot()
        width = min(max(width, least.width, least.height * ratio), room.width, (room.height - 32) * ratio)
        return CGSize(width: width.rounded(), height: (width / ratio).rounded())
    }

    func position(_ point: CGPoint) -> UInt64 {
        let x = UInt64(max(0, min(65535, (point.x - rect.minX) * 65536 / rect.width)))
        let y = UInt64(max(0, min(65535, (rect.maxY - point.y) * 65536 / rect.height)))
        return (y << 16) | x
    }
}

/// A click of the user opens one Mac panel, within a second.
struct UserClick {
    /// The requests that use what a click promised in 13. Any other drops it.
    static func keepsFiles(_ kind: UInt8) -> Bool { [7, 10, 14, 15, 16].contains(kind) }

    private var releasedAt: CFTimeInterval?

    /// Also when the user allows a permission that a click led to: the click
    /// holds again, however long the prompt was read.
    mutating func release(at now: CFTimeInterval = CACurrentMediaTime()) { releasedAt = now }

    mutating func consume(at now: CFTimeInterval = CACurrentMediaTime(), within seconds: Double = 1) -> Bool {
        defer { releasedAt = nil }
        return releasedAt.map { now - $0 <= seconds } ?? false
    }
}

// A script of the instrumented build may drive a window that has no focus,
// while the person works in another one. The product never does.
#if AETHER_APP_SCRIPT
let aside = ProcessInfo.processInfo.environment["AETHER_SCRIPT_ASIDE"] == "1"
#else
private let aside = false
#endif

@MainActor
final class AndroidContent: NSView {
    override var acceptsFirstResponder: Bool { true }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { aside }
    var deliver: ((UInt64) -> Void)?
    /// An event of the mouse that the app has just received.
    var heard: ((NSEvent) -> Void)?
    private var keys = [UInt16: UInt64]()
    #if AETHER_DRAWABLE_EVIDENCE || AETHER_COUNTER_CLICKS
    // Automated captures must not forward unrelated typing from the host.
    // Only the synchronous event sent by this window's fixture is admitted.
    weak var scriptedEvent: NSEvent?
    #endif
    private func accepts(_ event: NSEvent) -> Bool {
        // Do not remember a down event if its matching up would be orphaned.
        guard deliver != nil, let window, event.windowNumber == window.windowNumber,
              aside || NSApp.isActive && window.isKeyWindow else { return false }
        #if AETHER_DRAWABLE_EVIDENCE || AETHER_COUNTER_CLICKS
        return event === scriptedEvent
        #else
        return true
        #endif
    }
    // Editing shortcuts stay in the focused Android environment. Never
    // synchronize the system pasteboard implicitly.
    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        // There is no menu bar item to carry the shortcut of the Mac.
        if event.type == .keyDown, !event.isARepeat, accepts(event),
           event.modifierFlags.intersection([.command,.control,.shift,.option]) == [.command,.control],
           event.charactersIgnoringModifiers?.lowercased() == "f" {
            window?.toggleFullScreen(nil)
            return true
        }
        guard accepts(event), window?.isKeyWindow == true, window?.firstResponder === self,
              event.type == .keyDown,
              event.modifierFlags.intersection([.command,.control,.shift,.option]) == .command,
              let key = event.charactersIgnoringModifiers?.lowercased(),
              ["a","c","v","x","["].contains(key), let scalar = key.utf8.first else {
            return super.performKeyEquivalent(with: event)
        }
        if !event.isARepeat {
            // Command-[ goes back on the Mac. Escape is Android's back key here.
            let chord = key == "[" ? 27 : UInt64(scalar) | (2 << 16)
            deliver?((4 << 32) | chord)
            deliver?((5 << 32) | chord)
        }
        return true
    }
    // The state of a dead key that still waits for its letter.
    private var dead: UInt32 = 0

    /// What a key types on the current host layout, dead keys included.
    /// AppKit alone reports a dead key as empty text.
    private func typed(_ event: NSEvent) -> String {
        let text = event.characters ?? ""
        guard text.isEmpty || dead != 0 else { return text }
        guard let source = TISCopyCurrentKeyboardLayoutInputSource()?.takeRetainedValue(),
              let raw = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData) else {
            dead = 0
            return text.isEmpty && event.keyCode == 39 ? "'" : text
        }
        let layout = Unmanaged<CFData>.fromOpaque(raw).takeUnretainedValue() as Data
        var modifiers = 0
        if event.modifierFlags.contains(.shift) { modifiers |= shiftKey }
        if event.modifierFlags.contains(.option) { modifiers |= optionKey }
        if event.modifierFlags.contains(.capsLock) { modifiers |= alphaLock }
        var units = [UniChar](repeating: 0, count: 4), count = 0
        let status = layout.withUnsafeBytes { bytes in
            UCKeyTranslate(bytes.bindMemory(to: UCKeyboardLayout.self).baseAddress!, event.keyCode,
                           UInt16(kUCKeyActionDown), UInt32(modifiers >> 8) & 0xff, UInt32(LMGetKbdType()),
                           0, &dead, units.count, &count, &units)
        }
        guard status == noErr else { dead = 0; return text }
        return String(utf16CodeUnits: units, count: count)
    }

    /// Android key presses for one character. Virtual.kcm has the accents as
    /// dead keys under Alt (3 << 16), so a letter follows its accent.
    func strokes(_ character: Character, shift: Bool) -> [UInt64]? {
        let alt: UInt64 = 3 << 16
        if let scalar = character.unicodeScalars.first, character.unicodeScalars.count == 1 {
            let key = UInt64(scalar.value)
            if key <= 127 || (0xf700...0xf703).contains(key) { return [key | (shift ? 1 << 16 : 0)] }
            switch character {
            case "ç": return [99 | alt]
            case "Ç": return [67 | alt]
            case "ß": return [115 | alt]
            case "´": return [101 | alt, 32]
            case "¨": return [117 | alt, 32]
            default: break
            }
        }
        let parts = Array(String(character).decomposedStringWithCanonicalMapping.unicodeScalars)
        let accents: [UInt32: UInt64] = [0x300: 96, 0x301: 101, 0x302: 105, 0x303: 110, 0x308: 117]
        guard parts.count == 2, parts[0].isASCII, parts[0].properties.isAlphabetic,
              let accent = accents[parts[1].value] else { return nil }
        return [accent | alt, UInt64(parts[0].value)]
    }

    /// A key can be struck again before the finger that typed it is up.
    private func release(_ bits: UInt64) {
        func letter(_ bits: UInt64) -> UInt64 {
            let key = bits & 0xffff
            return (65...90).contains(key) ? key + 32 : key
        }
        for (code, held) in keys where letter(held) == letter(bits) {
            keys[code] = nil
            deliver?((5 << 32) | held)
        }
    }

    private var wheel = CGPoint.zero
    override func scrollWheel(with event: NSEvent) {
        guard accepts(event) else { return }
        scroll(event.locationInWindow, event.scrollingDeltaX, event.scrollingDeltaY, event.hasPreciseScrollingDeltas)
        heard?(event)
    }
    func scroll(_ location: NSPoint, _ dx: CGFloat, _ dy: CGFloat, _ precise: Bool) {
        guard !dragging, let area = viewport, area.rect.width > 0 else { return }
        let point = convert(location, from: nil)
        guard area.rect.contains(point), let size = presentedSize else { return }
        // Points to Canvas pixels. A mouse without precise deltas counts lines.
        let scale = size.width / area.rect.width * (precise ? 1 : 16)
        // Android counts a horizontal scroll towards the right as positive.
        wheel.x -= dx * scale
        wheel.y += dy * scale
        let x = max(-1023, min(1023, wheel.x.rounded(.towardZero)))
        let y = max(-1023, min(1023, wheel.y.rounded(.towardZero)))
        guard x != 0 || y != 0 else { return }
        wheel = CGPoint(x: wheel.x - x, y: wheel.y - y)
        if abs(wheel.x) > 1023 || abs(wheel.y) > 1023 { wheel = .zero }
        let bits = { (value: CGFloat) in UInt64(bitPattern: Int64(value)) & 0x7ff }
        deliver?((7 << 32) | area.position(point) | bits(y) << 40 | bits(x) << 51)
    }
    override func keyDown(with event: NSEvent) {
        guard accepts(event) else { return }

        if event.modifierFlags.contains(.command), performKeyEquivalent(with: event) { return }
        guard aside || window?.isKeyWindow == true,
              event.modifierFlags.intersection([.command,.control]).isEmpty else { return }
        if event.isARepeat {
            if let bits = keys[event.keyCode] { deliver?((6 << 32) | bits) }
            return
        }
        guard keys[event.keyCode] == nil else { return }
        let shift = event.modifierFlags.contains(.shift)
        let presses = typed(event).compactMap { strokes($0, shift: shift) }.flatMap { $0 }
        for (index, bits) in presses.enumerated() {
            release(bits)
            deliver?((4 << 32) | bits)
            if index == presses.count - 1 { keys[event.keyCode] = bits } else { deliver?((5 << 32) | bits) }
        }
    }
    override func keyUp(with event: NSEvent) {
        guard accepts(event) else { return }

        if let bits = keys.removeValue(forKey: event.keyCode) { deliver?((5 << 32) | bits) }
    }
    // A relayout invalidates the old coordinate space until the new
    // drawable has actually reached the display. Keyboard focus is separate.
    var desktop = false
    var displayedScale = PresentationArea.desktopScale
    var presentedSize: CGSize?
    #if AETHER_COUNTER_CLICKS
    private var gesture = 0
    #endif
    var click = UserClick()

    private var dragging = false
    private var position: UInt64 = 0

    override func mouseDown(with event: NSEvent) {
        guard accepts(event) else { return }

        guard !dragging, let area = viewport, area.rect.contains(convert(event.locationInWindow, from: nil)) else { return }
        click = UserClick()
        dragging = true
        emit(0, event)
        heard?(event)
    }
    override func mouseDragged(with event: NSEvent) {
        guard accepts(event) else { return }
        guard dragging else { return }
        emit(2, event)
        heard?(event)
    }
    // Android has no such button here. It is for a page.
    override func rightMouseDown(with event: NSEvent) { heard?(event) }
    override func rightMouseUp(with event: NSEvent) { heard?(event) }
    override func mouseUp(with event: NSEvent) {
        guard accepts(event) else { return }

        if dragging {
            click.release()
            emit(1, event)
            heard?(event)
            dragging = false
        }
    }
    func cancel() {
        click = UserClick()
        dead = 0
        wheel = .zero
        for bits in keys.values { deliver?((5 << 32) | bits) }
        keys.removeAll()
        if dragging { deliver?((3 << 32) | position); dragging = false }
    }
    private var viewport: PresentationArea? {
        presentedSize.flatMap {
            PresentationArea(bounds: desktop ? PresentationArea.desktopRect(bounds, $0, scale: displayedScale) : bounds, size: $0)
        }
    }
    private func emit(_ action: UInt64, _ event: NSEvent) {
        #if AETHER_COUNTER_CLICKS
        let received = CACurrentMediaTime()
        if action == 0 { gesture += 1 }
        #endif
        guard let area = viewport else { cancel(); return }
        position = area.position(convert(event.locationInWindow, from: nil))
        #if AETHER_COUNTER_CLICKS
        let mapped = CACurrentMediaTime()
        #endif
        deliver?((action << 32) | position)
        #if AETHER_COUNTER_CLICKS
        let sent = CACurrentMediaTime()
        print("pointer id=\(gesture) action=\(action) received_ns=\(UInt64(received * 1e9)) mapped_ns=\(UInt64(mapped * 1e9)) sent_ns=\(UInt64(sent * 1e9))")
        #endif
    }
}

#if AETHER_DRAWABLE_EVIDENCE || AETHER_KEY_SEQUENCE || AETHER_PAIR || AETHER_COUNTER_CLICKS
extension NSWindow {
    // Reserve host chrome below the title. Never overlay the APK, resize
    // its viewport or change the coordinate space of the input responder.
    func showAutomationWarning() {
        let size = contentLayoutRect.size
        let strip = NSView(frame: NSRect(x: 0, y: 0, width: size.width, height: 36))
        strip.autoresizingMask = [.width]
        strip.wantsLayer = true
        strip.layer?.backgroundColor = NSColor(srgbRed: 1, green: 0.81, blue: 0.12, alpha: 1).cgColor
        let label = NSTextField(labelWithString: "NÃO TIRAR O FOCO")
        label.textColor = .black
        label.font = .systemFont(ofSize: 16, weight: .bold)
        label.alignment = .center
        label.sizeToFit()
        label.frame = NSRect(x: 0, y: floor((36 - label.frame.height) / 2),
                             width: size.width, height: label.frame.height)
        label.autoresizingMask = [.width]
        strip.addSubview(label)
        let accessory = NSTitlebarAccessoryViewController()
        accessory.layoutAttribute = .bottom
        accessory.view = strip
        addTitlebarAccessoryViewController(accessory)
        setContentSize(size)
    }

    /// NSEvent has no public scroll constructor bound to a window.
    func sendFixtureScroll(_ location: NSPoint, _ dy: CGFloat) {
        guard aside || isKeyWindow, let view = contentView as? AndroidContent else { return }
        view.scroll(location, 0, dy, true)
        // The page at that place gets an event too, as from a real wheel.
        guard let heard = view.heard, let screen = NSScreen.screens.first,
              let made = CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1, wheel1: Int32(dy),
                                 wheel2: 0, wheel3: 0) else { return }
        made.location = CGPoint(x: location.x, y: screen.frame.height - location.y)
        if let event = NSEvent(cgEvent: made) { heard(event) }
    }

    func sendFixtureEvent(_ event: NSEvent, shortcut: Bool = false) {
        #if AETHER_DRAWABLE_EVIDENCE || AETHER_COUNTER_CLICKS
        guard event.windowNumber == windowNumber, let view = contentView as? AndroidContent else { return }
        view.scriptedEvent = event
        defer { view.scriptedEvent = nil }
        #endif
        if shortcut { _ = performKeyEquivalent(with: event) }
        else { sendEvent(event) }
    }
}
#endif

// A drawable notification cannot by itself prove that the GPU command
// succeeded. The callbacks may arrive in either order, on different threads.
// Join them on the main actor, once per attempt, before issuing a receipt.
struct DisplayReceipt {
    enum Signal { case gpu(Bool), display(TimeInterval) }
    enum Decision: Equatable { case wait, fail, dropped, presented(TimeInterval) }
    private var completed = false
    private var timestamp: TimeInterval?
    private var consumed = false

    mutating func accept(_ signal: Signal) -> Decision {
        guard !consumed else { return .fail }
        switch signal {
        case .gpu(let success):
            guard !completed, success else { consumed = true; return .fail }
            completed = true
        case .display(let time):
            guard timestamp == nil, time.isFinite, time >= 0 else { consumed = true; return .fail }
            timestamp = time
        }
        guard completed, let timestamp else { return .wait }
        consumed = true
        return timestamp == 0 ? .dropped : .presented(timestamp)
    }
}

/// A drawable dropped while the window is not visible on screen says nothing
/// about the producer. Visible drops spend the budget. After the first
/// presentation an occluded drop keeps it and waits for AppKit to report the
/// window visible again. Before that, AppKit publishes the occlusion state of
/// a newly shown window late, so the first frame keeps the vsync retry. With
/// that budget spent, a window still covered was born behind others and waits.
/// A display that is off, or has just come back, drops frames of any window:
/// those keep the budget too. The display link does not fire while it is off.
enum DropRetry: Equatable {
    case retry(Int), awaitVisible, fail

    static func after(_ attempts: Int, visible: Bool, presented: Bool, dark: Bool = false) -> DropRetry {
        if presented && !visible { return .awaitVisible }
        if dark { return .retry(attempts) }
        if attempts > 1 { return .retry(attempts - 1) }
        return visible ? .fail : .awaitVisible
    }
}

/// How long the window may rest before macOS drops what it presents next. That
/// differs between Macs, displays and states of one Mac, so it is learned from
/// what the system drops and what it takes. The first value is a guess, for the
/// time until something was seen.
struct RestLimit {
    /// The refreshes for which the image may be presented again. That is no
    /// help after a rest that was not even as long, and a frame dropped in an
    /// animation says nothing about resting.
    static let refreshes = 6
    private(set) var seconds = 0.7

    /// The first image after `rest` was dropped, or it was shown. One answer
    /// against the limit never settles it, since both happen for other reasons
    /// too. A drop moves it halfway and an image that was shown only an eighth:
    /// presenting once too often costs a refresh, and a drop two or three.
    mutating func learn(_ rest: Double, dropped: Bool, refresh: Double) {
        guard rest.isFinite, rest > refresh * Double(Self.refreshes),
              dropped ? rest < seconds : rest > seconds else { return }
        seconds += (rest - seconds) / (dropped ? 2 : 8)
    }
}

/// One layer of a frame that the window mixes, as its shader reads it.
struct Layer {
    var frame, crop, color: SIMD4<Float>
    var clip: SIMD4<Int32>
    var alpha, opaque: Float
    var picture: Int32 // below zero for a color

    init(_ wire: AetherLayer, picture: Int32) {
        frame = SIMD4(wire.frame.0, wire.frame.1, wire.frame.2, wire.frame.3)
        crop = SIMD4(Float(wire.crop.0), Float(wire.crop.1), Float(wire.crop.2), Float(wire.crop.3))
        color = SIMD4(Float(wire.color & 255), Float(wire.color >> 8 & 255), Float(wire.color >> 16 & 255),
                      Float(wire.color >> 24)) / 255
        clip = SIMD4(wire.clip.0, wire.clip.1, wire.clip.2, wire.clip.3)
        alpha = wire.alpha
        opaque = wire.flags & AETHER_LAYER_OPAQUE != 0 ? 1 : 0
        self.picture = picture
    }
}

#if !AETHER_WINDOW_CHECKS
@main
#endif
@MainActor
final class AndroidWindow: NSObject, NSWindowDelegate, NSApplicationDelegate {
    private let channel = Int32(CommandLine.arguments[1])!
    private let producer = UInt32(CommandLine.arguments[2])!
    #if AETHER_HOSTED_PRESENTATION
    private let loading = DockLoading()
    #endif
    private let hold = Int(CommandLine.arguments[4])!
    private var window: NSWindow?
    private var layer: CAMetalLayer?
    /// The least alpha of a pixel: one until a page is behind the picture.
    private var least: Float = 1
    private struct IosKey: Hashable {
        let token: UInt64
        let slot: UInt32
        let gen: UInt32
    }
    private var renderer: MTLComputePipelineState?
    private var iosRenderer: MTLComputePipelineState?
    /// For frames of several layers. Most windows never get one.
    private var layerRenderer: MTLComputePipelineState?
    private var library: MTLLibrary?
    private var preparingLayers = false
    private var queue: MTLCommandQueue?
    private var source: DispatchSourceRead?
    private var iosRecv: mach_port_t = mach_port_t(MACH_PORT_NULL)
    private var iosTextures: [IosKey: MTLTexture] = [:]
    private var iosSource: DispatchSourceMachReceive?
    private var iosFrames = 0, iosImported = 0, iosEvicted = 0, iosRefused = 0, memoryFrames = 0, mixedFrames = 0
    private var last: Int64 = 0
    private var pending: Int64?
    private var retained: MTLBuffer?
    /// What a frame in GPU memory shows: one picture as it is, or layers.
    fileprivate struct Picture {
        var textures: [MTLTexture]
        var opaque = false
        var layers: [Layer] = []
    }
    private var retainedIos: Picture?
    private var iosFrame: [(IOSurfaceRef, CFTypeRef)] = [] // which frame of their slots the pending one is

    /// A frame after the pending one, which still waits for the screen. That
    /// takes the window server two or three refreshes. Two frames are drawn at
    /// most, since the layer has three drawables and one is on the screen. One
    /// more waits here, to be drawn the moment there is room.
    private struct Next {
        let number: Int64
        let picture: Picture
        let mark: [(IOSurfaceRef, CFTypeRef)]
        let receivedAt: Double
        var drawn = false
        var receipt = DisplayReceipt()
        var decision = DisplayReceipt.Decision.wait
        var attempts = 8
    }
    private var next: [Next] = []
    /// The screen went past these. The frame shown after them answers for all,
    /// in order.
    private var overtaken: [Int64] = []
    private var drawnAt = 0.0
    /// The last frame that the producer knows the GPU is done with.
    private var announced: Int64?
    private var dummyBuffer: MTLBuffer?
    private var panel: MTLBuffer?
    private var geometry = SIMD4<Float>.zero
    private var dimensions = SIMD2<Int32>.zero
    // Windows without focus over the base and its modal, by wire slot.
    private var overlays = [MTLBuffer?](repeating: nil, count: 6)
    private var overlayPoses = [SIMD4<Float>](repeating: .zero, count: 6)
    private var overlaySizes = [SIMD2<Int32>](repeating: .zero, count: 6)
    private var panelSequence: Int64 = 1 << 62
    private var modal = false
    private var dim: Float = 0
    private var retryLink: CADisplayLink?
    private var remaining = 0

    // After a while without a new image macOS drops what the window presents
    // for the next two or three refreshes. The app needs that long to answer an
    // input, so the input itself presents the image on screen again.
    // It carries no frame number, sends no receipt and changes no pixel.
    // After a shorter rest nothing is dropped, and the image presented again
    // only holds back the answer by a refresh (AET-214).
    private var warmLink: CADisplayLink?
    private var warmLeft = 0
    private var warmFlying = 0
    private var shownAt = 0.0
    private var restLimit = RestLimit()

    private func warm() {
        guard warmLink == nil, pending == nil, last > 0, !ending, !closing,
              CACurrentMediaTime() - shownAt > restLimit.seconds,
              window?.occlusionState.contains(.visible) == true,
              let view = window?.contentView else { return }
        warmLeft = RestLimit.refreshes
        let link = view.displayLink(target: self, selector: #selector(presentAgain))
        warmLink = link
        link.add(to: .main, forMode: .common)
        presentAgain()
    }

    @objc private func presentAgain() {
        // Never hold the drawable that the next frame of the app needs.
        guard warmFlying < 2 else { return }
        guard warmLeft > 0, pending == nil, !ending, !closing,
              let command = queue?.makeCommandBuffer(), let drawable = layer?.nextDrawable(),
              encodeActiveBase(command, drawable) else { coolDown(); return }
        let rest = warmLeft == RestLimit.refreshes ? CACurrentMediaTime() - shownAt : nil
        warmLeft -= 1
        warmFlying += 1
        drawable.addPresentedHandler { [weak self] result in
            let shown = result.presentedTime > 0
            RunLoop.main.perform(inModes: [.common]) { [weak self] in
                MainActor.assumeIsolated {
                    self?.warmFlying -= 1
                    self?.learn(rest, shown: shown)
                    if shown { self?.coolDown() }
                }
            }
        }
        command.present(drawable)
        command.commit()
    }

    /// What the first image after a rest tells about [`restLimit`]. A window
    /// that nobody sees or a display that is off drops everything.
    private func learn(_ rest: Double?, shown: Bool) {
        guard let rest, shown || (window?.occlusionState.contains(.visible) == true && !dark) else { return }
        restLimit.learn(rest, dropped: !shown, refresh: 1 / refreshRate)
        #if AETHER_COUNTER_CLICKS
        guard rest > 0.1 else { return }
        print("rest ms=\(Int(rest * 1000)) dropped=\(shown ? 0 : 1) limit_ms=\(Int(restLimit.seconds * 1000))")
        #endif
    }

    private func coolDown() {
        warmLink?.invalidate()
        warmLink = nil
    }

    @objc private func retryFrame() {
        retryLink?.invalidate()
        retryLink = nil
        let now = CACurrentMediaTime()
        // The link was held for that long because nothing was being shown.
        if now - deferredAt > 1 { wakingUntil = now + 2 }
        guard let number = pending, !ending else { return }
        if let ios = retainedIos { drawIos(ios, number, attempts: remaining) }
        else if let frame = retained { draw(frame, number, attempts: remaining) }
    }

    private var awaitingVisible = false

    func windowDidChangeOcclusionState(_ notification: Notification) {
        withdrawCovered()
        guard awaitingVisible, !ending, window?.occlusionState.contains(.visible) == true else { return }
        awaitingVisible = false
        print("window visible again")
        deferFrame(remaining)
    }

    // A closing window that is covered may never present again. Return the
    // offered frame by name, without a receipt, so the producer can finish.
    // The display link also stops while the window is off screen.
    private func withdrawCovered() {
        guard closing || closeDeferred, !ending, let pending,
              window?.occlusionState.contains(.visible) != true,
              awaitingVisible || retryLink != nil else { return }
        let number = overtaken.first ?? pending
        overtaken = []
        awaitingVisible = false
        retryLink?.invalidate()
        retryLink = nil
        self.pending = nil
        print("covered frame=\(number) withdrawn")
        if revoked { finish(true); return }
        // A window that never showed anything cannot ask to close. This says
        // both that it closes and that nobody saw the frame.
        let unseen = !closing
        if unseen {
            stopInput()
            print("closed unseen")
        }
        let kind: Int64 = unseen ? 12 : 10
        var packet = (Int64.min | (kind << 32) | (number >= 1 << 62 ? 0 : number)).littleEndian
        // A failed write means the producer already left. Its EOF decides.
        _ = write(channel, &packet, 8)
    }

    private var deferredAt = 0.0
    private var wakingUntil = 0.0

    /// The display is off, or came back less than two seconds ago.
    private var dark: Bool {
        CGDisplayIsAsleep(CGMainDisplayID()) != 0 || CACurrentMediaTime() < wakingUntil
    }

    private func deferFrame(_ attempts: Int) {
        guard !ending, let view = window?.contentView else { return }
        remaining = attempts
        deferredAt = CACurrentMediaTime()
        let link = view.displayLink(target: self, selector: #selector(retryFrame))
        retryLink = link
        link.add(to: .main, forMode: .common)
    }
    private var ending = false
    private var closeDeferred = false
    private var closing = false
    private var interacted = false
    // The producer withdrew after close while a frame it authorized as
    // visible was still in Metal (I-169-1). Finish that frame without a
    // receipt, then end; the close timeout still bounds the wait.
    private var revoked = false
    #if AETHER_COUNTER_CLICKS
    private var submitTime = 0.0
    private let clicks = CounterClicks()
    #endif
    private var receivedAt = 0.0
    private var mapTotal = 0.0
    #if AETHER_DRAWABLE_EVIDENCE
    private let evidence = DrawableEvidence()
    private let layoutProbe = LayoutProbe()
    #endif
    private var presentTotal = 0.0
    private var displayed = 0
    // Hidden preflight has no Canvas until the first validated packet.
    private var width = 0, height = 0
    private let desktop = PresentationArea.desktopExtent != nil
    private var frameScale = PresentationArea.desktopScale
    private var requestedScale = PresentationArea.desktopScale
    private var askedScale = PresentationArea.desktopScale
    private var full = SIMD2<Int>.zero
    private var resizing: SIMD2<Int>?
    private var requested: SIMD2<Int>?
    /// The last size sent, which the compositor gives to every Activity.
    private var asked: SIMD2<Int>?
    /// The size a video gave the window, and the one it had before.
    private var shaped: CGSize?
    private var shapeless: CGSize?
    /// Where the size that the user chose goes, and why it is not theirs now.
    private let chosen = ProcessInfo.processInfo.environment["AETHER_WINDOW_SIZE_FD"].flatMap { Int32($0) }
    private var whole = false
    private var placing = false

    /// The Core reads the last one when the session ends.
    private func keepSize() {
        guard let chosen, chosen > 2, let window, window.isVisible, !whole, !placing, !ending,
              !window.styleMask.contains(.fullScreen) else { return }
        let size = window.contentLayoutRect.size
        let sides = [size.width, size.height].map { UInt32(min(4096, max(240, $0.rounded()))).littleEndian }
        _ = sides.withUnsafeBytes { pwrite(chosen, $0.baseAddress, $0.count, 0) }
    }

    static func main() {
        #if AETHER_COUNTER_CLICKS
        // The supervisor may end this process. Keep the lines that say why.
        setvbuf(stdout, nil, _IOLBF, 0)
        #endif
        #if AETHER_APP_SCRIPT
        // The script and its evidence directory, both absolute (build 42).
        guard CommandLine.arguments.count == 7, CommandLine.arguments[5].hasPrefix("/"),
              CommandLine.arguments[6].hasPrefix("/") else { exit(2) }
        #elseif AETHER_COUNTER_CLICKS
        guard CommandLine.arguments.count == 6, CommandLine.arguments[3] == "Counter",
              CommandLine.arguments[4] == "25", CommandLine.arguments[5].hasPrefix("/") else { exit(2) }
        #endif
        let app = NSApplication.shared
        let owner = AndroidWindow()
        #if AETHER_HOSTED_PRESENTATION && !AETHER_APP_SCRIPT && !AETHER_COUNTER_CLICKS && !AETHER_DRAWABLE_EVIDENCE
        app.delegate = owner
        if ProcessInfo.processInfo.environment["AETHER_PRESENTER_DOCK"] == "1" {
            ProcessInfo.processInfo.processName = Self.shownName
            app.setActivationPolicy(.regular)
            if let path = ProcessInfo.processInfo.environment["AETHER_PRESENTER_ICON"],
               let icon = NSImage(contentsOfFile: path) {
                app.applicationIconImage = icon
            }
        } else {
            app.setActivationPolicy(.accessory)
        }
        #else
        app.setActivationPolicy(.accessory)
        #endif
        app.finishLaunching()
        #if AETHER_HOSTED_PRESENTATION
        owner.loading.begin()
        #endif
        // Only the admitted graphical session starts this presenter. Overlap
        // its pipeline with Canvas, keeping the window gated on the first packet.
        let start = CACurrentMediaTime()
        guard owner.prepareRenderer() else { owner.finish(false); return }
        print("renderer_prepare_ms=\((CACurrentMediaTime() - start) * 1000)")
        // present_visual attaches the Activity before spawning this process.
        // No ordering, focus, event delivery or presentation receipt here.
        #if AETHER_HOSTED_PRESENTATION
        guard owner.prepareHidden() else { owner.finish(false); return }
        #elseif AETHER_COUNTER_CLICKS
        if ProcessInfo.processInfo.environment["AETHER_TEST_PREPARE_HIDDEN"] == "1",
           !owner.prepareHidden() { owner.finish(false); return }
        #endif
        #if AETHER_HOSTED_PRESENTATION
        owner.observeDock()
        #endif
        owner.observeActions()
        owner.observe()
        withExtendedLifetime(owner) { app.run() }
    }

    private func prepareHidden() -> Bool {
        let begin = CACurrentMediaTime()
        guard prepareWindow(), let window, !window.isVisible, !window.isKeyWindow else { return false }
        print("window_hidden_ms=\((CACurrentMediaTime() - begin) * 1000)")
        return true
    }

    // This descriptor is inherited only by the verified AppKit adapter.
    // A datagram is one complete request, never a stream of guest parcels.
    private var actionSource: DispatchSourceRead?
    /// The first pieces of a text that does not fit in one message.
    private var sharing = ""
    /// Files that the last click may still share.
    private var filesDue = 0
    private var toast: NSTextField?
    /// Aether Settings was opened, and the app waits for the user to be back.
    private var away = false
    /// When the user last declined an automatic prompt to open Aether Settings.
    private var settingsDeclinedAt: CFTimeInterval?
    /// Avoid flooding prompts if an app retries right after a refusal.
    private let settingsDeclineCooldown: CFTimeInterval = 60

    private func sendSettingsLeft() {
        guard !ending, let channel = actionSource, !channel.isCancelled else { return }
        var answer: UInt8 = 3
        if send(Int32(channel.handle), &answer, 1, MSG_DONTWAIT) != 1 { channel.cancel() }
    }

    /// The first thing the user does here again tells the authority, whether
    /// the settings are still open or not.
    private func settingsLeft() {
        guard away else { return }
        away = false
        // What the user went there for goes on without another click.
        (window?.contentView as? AndroidContent)?.click.release()
        sendSettingsLeft()
        print("settings left")
    }

    // The web pages of the app live in a library that opens with the first one.
    private var pages: UnsafeMutableRawPointer?
    private var pagesSource: DispatchSourceRead?

    private func observePages() {
        let environment = ProcessInfo.processInfo.environment
        guard let argument = environment["AETHER_WINDOW_PAGES_FD"], let fd = Int32(argument), fd > 2,
              let path = environment["AETHER_WINDOW_PAGES_LIBRARY"] else { return }
        guard fcntl(fd, F_SETFD, FD_CLOEXEC) == 0 else { Darwin.close(fd); return }
        let input = DispatchSource.makeReadSource(fileDescriptor: fd, queue: .main)
        input.setEventHandler { [weak self] in
            MainActor.assumeIsolated {
                guard let self, let view = self.window?.contentView, !self.ending else { return }
                self.pagesSource?.cancel()
                self.pagesSource = nil
                var first: UInt8 = 0
                guard recv(fd, &first, 1, MSG_PEEK | MSG_DONTWAIT) == 1 else { Darwin.close(fd); return }
                guard let library = dlopen(path, RTLD_NOW | RTLD_LOCAL),
                      let start = dlsym(library, "aether_web_start") else {
                    print("web: library unavailable")
                    Darwin.close(fd)
                    return
                }
                self.pages = library
                // The pages are behind the picture, which is clear there.
                self.least = 0
                self.layer?.isOpaque = false
                self.layer?.zPosition = 1
                if let hear = dlsym(library, "aether_web_pointer") {
                    typealias Hear = @convention(c) (UnsafeRawPointer) -> Void
                    let tell = unsafeBitCast(hear, to: Hear.self)
                    (view as? AndroidContent)?.heard = { tell(Unmanaged.passUnretained($0).toOpaque()) }
                }
                typealias Start = @convention(c) (Int32, UnsafeMutableRawPointer) -> Void
                unsafeBitCast(start, to: Start.self)(fd, Unmanaged.passUnretained(view).toOpaque())
                self.placePages()
            }
        }
        pagesSource = input
        input.resume()
    }

    /// The pages follow the picture of the app.
    private func placePages() {
        guard let pages, let layer, let view = window?.contentView, width > 0,
              let place = dlsym(pages, "aether_web_layout") else { return }
        let area = desktop ? layer.frame
            : PresentationArea(bounds: view.bounds, size: CGSize(width: width, height: height))?.rect ?? .zero
        typealias Place = @convention(c) (Double, Double, Double, Double, Double) -> Void
        unsafeBitCast(place, to: Place.self)(area.minX, area.minY, area.width, area.height, Double(width))
    }

    private func observeActions() {
        guard let argument = ProcessInfo.processInfo.environment["AETHER_WINDOW_ACTIONS_FD"],
              let fd = Int32(argument), fd > 2 else { return }
        guard fcntl(fd, F_SETFD, FD_CLOEXEC) == 0 else { Darwin.close(fd); return }
        let input = DispatchSource.makeReadSource(fileDescriptor: fd, queue: .main)
        input.setCancelHandler { Darwin.close(fd) }
        input.setEventHandler { [weak self] in
            MainActor.assumeIsolated {
                guard let self, !self.ending else { return }
                var bytes = [UInt8](repeating: 0, count: 4097)
                let size = recv(fd, &bytes, bytes.count, MSG_DONTWAIT)
                if size < 0 && (errno == EAGAIN || errno == EINTR) { return }
                guard (1...4096).contains(size),
                      let text = String(bytes: bytes[1..<size], encoding: .utf8) else {
                    self.actionSource?.cancel()
                    return
                }
                var receipt: UInt8 = self.performAction(bytes[0], text) ? 1 : 0
                if send(fd, &receipt, 1, MSG_DONTWAIT) != 1 { self.actionSource?.cancel() }
            }
        }
        actionSource = input
        input.resume()
    }

    private func performAction(_ kind: UInt8, _ text: String) -> Bool {
        if kind == 4 && text.isEmpty {
            guard let toast else { return false }
            toast.removeFromSuperview()
            self.toast = nil
            print("toast hidden")
            return true
        }
        // The last Activity finished on its own. Close as the user would.
        if kind == 6 && text.isEmpty {
            guard let window else { return false }
            _ = windowShouldClose(window)
            return true
        }
        // The app asks when it wants to, as on Android, and the sheet waits for
        // the user even if another application is in front.
        if kind == 11 { return askPermission(text.components(separatedBy: "\n")) }
        if kind == 17 { return chooseAccount(text.components(separatedBy: "\n")) }
        if kind == 12 { return openSettings(text.components(separatedBy: "\n")) }
        // A store asks after its download, long after the click.
        if kind == 16 && filesDue != 1 { return askInstaller(URL(fileURLWithPath: text, isDirectory: true)) }
        guard !closing, last > 0, !text.isEmpty, let window, window.isKeyWindow,
              NSApp.isActive, window.occlusionState.contains(.visible),
              let view = window.contentView as? AndroidContent else { return false }
        if !UserClick.keepsFiles(kind) {
            sharing = ""
            filesDue = 0
        }
        switch kind {
        case 7, 10:
            guard filesDue > 0 || !sharing.isEmpty || view.click.consume(), window.attachedSheet == nil else { return false }
            sharing += text
            if kind == 10 { return true }
            filesDue = 0
            return share([sharing], over: view)
        case 13:
            guard let count = Int(text), count > 0, view.click.consume(), window.attachedSheet == nil else { return false }
            filesDue = count
            return true
        case 14:
            let folder = URL(fileURLWithPath: text, isDirectory: true)
            guard filesDue > 0, window.attachedSheet == nil, let files = try? FileManager.default
                .contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)
                .sorted(by: { $0.lastPathComponent < $1.lastPathComponent }), files.count == filesDue else { return false }
            filesDue = 0
            return share(sharing.isEmpty ? files : [sharing] + files, over: view)
        case 15:
            let parts = text.split(separator: "\n", maxSplits: 2).map(String.init)
            guard filesDue == 1, parts.count == 3, window.attachedSheet == nil else { return false }
            filesDue = 0
            return show(URL(fileURLWithPath: parts[2], isDirectory: true), mime: parts[1],
                        choosing: parts[0] == "1", over: view)
        case 16:
            guard filesDue == 1, window.attachedSheet == nil else { return false }
            filesDue = 0
            return installApk(URL(fileURLWithPath: text, isDirectory: true))
        case 12:
            return false
        case 8, 9:
            guard view.click.consume(), window.attachedSheet == nil, toast == nil,
                  let source = actionSource, !source.isCancelled else { return false }
            return chooseDocument(text.components(separatedBy: "\n"), saving: kind == 9, over: window)
        case 1:
            guard view.click.consume(), let url = WebHandoff.destination(text) else { return false }
            #if AETHER_APP_SCRIPT || AETHER_COUNTER_CLICKS || AETHER_DRAWABLE_EVIDENCE
            guard NSWorkspace.shared.urlForApplication(toOpen: url) != nil else { return false }
            print("web handoff resolved, automation denied")
            return false
            #else
            return NSWorkspace.shared.open(url)
            #endif
        case 5:
            guard view.click.consume(), window.attachedSheet == nil, toast == nil,
                  let source = actionSource else { return false }
            let parts = text.split(separator: "\n", omittingEmptySubsequences: false)
            guard parts.count > 1, let selected = Int(parts[0]), parts.indices.contains(selected)
                else { return false }
            let alert = NSAlert()
            alert.messageText = "Idioma do aplicativo"
            alert.informativeText = "O aplicativo passa a usar o idioma escolhido."
            alert.addButton(withTitle: "Salvar")
            alert.addButton(withTitle: "Cancelar")
            let menu = NSPopUpButton(frame: NSRect(x: 0, y: 0, width: 300, height: 26))
            menu.addItem(withTitle: "Padrão do sistema")
            for value in parts.dropFirst() {
                let tag = String(value)
                let label = Locale.current.localizedString(forIdentifier: tag) ?? tag
                menu.addItem(withTitle: "\(label) (\(tag))")
            }
            guard menu.numberOfItems == parts.count else { return false }
            menu.selectItem(at: selected)
            alert.accessoryView = menu
            alert.beginSheetModal(for: window) { [weak self] response in
                guard let self, !self.ending, !self.closing,
                      let channel = self.actionSource, !channel.isCancelled else { return }
                let save = response == .alertFirstButtonReturn && menu.indexOfSelectedItem >= 0
                var choice = (save ? UInt16(menu.indexOfSelectedItem) : UInt16.max).bigEndian
                if send(Int32(channel.handle), &choice, 2, MSG_DONTWAIT) != 2 { channel.cancel() }
                if !save { print("locale picker cancelled") }
            }
            guard !source.isCancelled else { return false }
            print("locale picker shown choices=\(parts.count - 1)")
            #if AETHER_APP_SCRIPT || AETHER_COUNTER_CLICKS || AETHER_DRAWABLE_EVIDENCE
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) {
                if window.attachedSheet === alert.window {
                    // The audit only saves a language that its caller names.
                    let tag = ProcessInfo.processInfo.environment["AETHER_AUDIT_LANGUAGE"]
                    let choice = tag.flatMap { parts.dropFirst().firstIndex(of: Substring($0)) }
                    if let choice { menu.selectItem(at: choice) }
                    window.endSheet(alert.window, returnCode: choice == nil
                        ? .alertSecondButtonReturn : .alertFirstButtonReturn)
                }
            }
            #endif
            return true
        case 2, 3:
            guard toast == nil else { return false }
            let label = NSTextField(wrappingLabelWithString: text)
            label.maximumNumberOfLines = 2
            label.lineBreakMode = .byTruncatingTail
            label.textColor = .white
            label.drawsBackground = true
            label.backgroundColor = .black.withAlphaComponent(0.86)
            label.alignment = .center
            label.isSelectable = false
            label.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(label)
            NSLayoutConstraint.activate([
                label.centerXAnchor.constraint(equalTo: view.centerXAnchor),
                label.bottomAnchor.constraint(equalTo: view.bottomAnchor, constant: -32),
                label.widthAnchor.constraint(lessThanOrEqualTo: view.widthAnchor, multiplier: 0.9)
            ])
            toast = label
            print("toast shown")
            return true
        default: return false
        }
    }

    /// A program of the Mac shows the file of the app. The Mac goes by the
    /// extension, so that is what tells whether the file is only shown.
    private func show(_ folder: URL, mime: String, choosing: Bool, over view: NSView) -> Bool {
        guard let files = try? FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil),
              files.count == 1, var file = files.first else { return false }
        if file.pathExtension.isEmpty, let own = UTType(mimeType: mime)?.preferredFilenameExtension {
            let named = file.appendingPathExtension(own)
            guard (try? FileManager.default.moveItem(at: file, to: named)) != nil else { return false }
            file = named
        }
        guard let type = UTType(filenameExtension: file.pathExtension), ShownFile.allowed(type),
              let usual = NSWorkspace.shared.urlForApplication(toOpen: file) else {
            print("view refused type=\(file.pathExtension)")
            return false
        }
        let others = choosing ? NSWorkspace.shared.urlsForApplications(toOpen: file).filter { $0 != usual } : []
        #if AETHER_APP_SCRIPT || AETHER_COUNTER_CLICKS || AETHER_DRAWABLE_EVIDENCE
        print("view resolved, automation denied file=\(file.lastPathComponent) bytes=\((try? Data(contentsOf: file))?.count ?? -1) app=\(usual.lastPathComponent) others=\(others.count)")
        return true
        #else
        guard choosing else {
            NSWorkspace.shared.open([file], withApplicationAt: usual, configuration: NSWorkspace.OpenConfiguration())
            return true
        }
        let menu = NSMenu()
        for program in [usual] + others.prefix(20) {
            let item = NSMenuItem(title: FileManager.default.displayName(atPath: program.path),
                                  action: #selector(openChosen(_:)), keyEquivalent: "")
            item.target = self
            item.representedObject = [file, program]
            item.image = NSWorkspace.shared.icon(forFile: program.path)
            item.image?.size = NSSize(width: 16, height: 16)
            menu.addItem(item)
        }
        let place = view.convert(view.window?.mouseLocationOutsideOfEventStream ?? .zero, from: nil)
        // The menu holds the main thread until it closes. Answer the app first.
        DispatchQueue.main.async { menu.popUp(positioning: nil, at: place, in: view) }
        return true
        #endif
    }

    @objc private func openChosen(_ item: NSMenuItem) {
        guard let pair = item.representedObject as? [URL], pair.count == 2 else { return }
        NSWorkspace.shared.open([pair[0]], withApplicationAt: pair[1], configuration: NSWorkspace.OpenConfiguration())
    }

    private func isArchive(_ file: URL) -> Bool {
        guard let values = try? file.resourceValues(forKeys: [.isRegularFileKey, .isSymbolicLinkKey]),
              values.isRegularFile == true, values.isSymbolicLink != true,
              let handle = try? FileHandle(forReadingFrom: file) else { return false }
        defer { try? handle.close() }
        return (try? handle.read(upToCount: 4)) == Data([0x50, 0x4b, 0x03, 0x04])
    }

    /// Opens the Aether Installer for a click of the last seconds, and
    /// otherwise asks. No to this is no to the installation: its files go, and
    /// the authority sees that as when the Aether Installer closes.
    private func askInstaller(_ folder: URL) -> Bool {
        guard !closing, !away, last > 0, let window, window.attachedSheet == nil else { return false }
        let view = window.contentView as? AndroidContent
        if window.isKeyWindow && NSApp.isActive && window.occlusionState.contains(.visible)
            && view?.click.consume(within: 10) == true { return installApk(folder) }
        #if AETHER_APP_SCRIPT || AETHER_COUNTER_CLICKS || AETHER_DRAWABLE_EVIDENCE
        print("installer refused without a click")
        return false
        #else
        toast?.removeFromSuperview()
        toast = nil
        let alert = NSAlert()
        alert.messageText = "“\(window.title)” quer instalar um aplicativo"
        alert.informativeText = "O Aether Installer mostra qual é o aplicativo antes de instalar."
        // A key typed for the app must not answer.
        alert.addButton(withTitle: "Continuar").keyEquivalent = ""
        alert.addButton(withTitle: "Cancelar").keyEquivalent = ""
        alert.beginSheetModal(for: window) { [weak self] response in
            guard let self, !self.ending else { return }
            if response == .alertFirstButtonReturn && self.installApk(folder) { return }
            let files = try? FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)
            for file in files ?? [] where file.pathExtension.lowercased() == "apk" {
                try? FileManager.default.removeItem(at: file)
            }
            print("installer declined")
        }
        print("installer prompt shown")
        return true
        #endif
    }

    private func installApk(_ folder: URL) -> Bool {
        guard let all = try? FileManager.default.contentsOfDirectory(
            at: folder,
            includingPropertiesForKeys: [.isRegularFileKey, .isSymbolicLinkKey],
            options: [.skipsHiddenFiles]
        ) else {
            print("installer refused unreadable staging folder")
            return false
        }
        let apks = all.filter { $0.pathExtension.lowercased() == "apk" }
        // More than one is an app that comes in several APKs. Aether checks
        // that they go together, and the user confirms all of them at once.
        guard !apks.isEmpty, apks.count == all.count, apks.allSatisfy(isArchive) else {
            print("installer refused invalid staged apk")
            return false
        }
        let file = apks.count == 1 ? apks[0] : folder
        let id = Bundle.main.object(forInfoDictionaryKey: "AetherInstaller") as? String ?? "dev.aether.installer"
        guard let installer = NSWorkspace.shared.urlForApplication(withBundleIdentifier: id) else {
            print("installer not installed id=\(id)")
            return false
        }
        #if AETHER_APP_SCRIPT || AETHER_COUNTER_CLICKS || AETHER_DRAWABLE_EVIDENCE
        print("installer resolved, automation denied file=\(file.lastPathComponent)")
        return true
        #else
        NSWorkspace.shared.open([file], withApplicationAt: installer, configuration: NSWorkspace.OpenConfiguration())
        print("installer opened file=\(file.lastPathComponent)")
        return true
        #endif
    }

    private func share(_ items: [Any], over view: NSView) -> Bool {
        sharing = ""
        #if AETHER_APP_SCRIPT || AETHER_COUNTER_CLICKS || AETHER_DRAWABLE_EVIDENCE
        let files = items.compactMap { $0 as? URL }
        let characters = items.compactMap { ($0 as? String)?.count }.reduce(0, +)
        guard ProcessInfo.processInfo.environment["AETHER_AUDIT_SHARE"] == "show" else {
            print("share resolved, automation denied characters=\(characters) files=\(files.map(\.lastPathComponent))")
            return true
        }
        #endif
        guard let window = view.window else { return false }
        let mouse = view.convert(window.mouseLocationOutsideOfEventStream, from: nil)
        let place = view.bounds.contains(mouse) ? mouse : NSPoint(x: view.bounds.midX, y: view.bounds.midY)
        let picker = NSSharingServicePicker(items: items)
        picker.show(relativeTo: NSRect(origin: place, size: NSSize(width: 1, height: 1)), of: view, preferredEdge: .minY)
        print("share picker shown")
        #if AETHER_APP_SCRIPT || AETHER_COUNTER_CLICKS || AETHER_DRAWABLE_EVIDENCE
        // The audit sees the picker and leaves. Nothing is ever sent.
        for file in files {
            print("share file=\(file.lastPathComponent) bytes=\((try? Data(contentsOf: file))?.count ?? -1)")
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 3) {
            print("share picker windows=\(NSApp.windows.filter { $0.isVisible && $0 !== window }.map { type(of: $0) })")
            picker.close()
        }
        #endif
        return true
    }

    /// The answer goes back to the authority alone: 1 allows and 2 denies.
    /// Opens the page of this installed app in Aether Settings. A recent click
    /// opens it directly; an automatic launch request asks the user first via
    /// a native consent sheet instead of silently aborting with START_ABORTED.
    private func openSettings(_ fields: [String]) -> Bool {
        guard !closing, !away, last > 0, let package = fields.first, !package.isEmpty,
              let window, window.attachedSheet == nil,
              let url = URL(string: "aether-settings://app/" + package) else { return false }
        let kind = fields.count > 1 ? fields[1] : ""
        let view = window.contentView as? AndroidContent
        let recentClick = window.isKeyWindow && NSApp.isActive
            && window.occlusionState.contains(.visible)
            && (view?.click.consume(within: 10) == true)
        guard NSWorkspace.shared.urlForApplication(toOpen: url) != nil else {
            print("settings not installed")
            return false
        }
        if recentClick {
            #if AETHER_APP_SCRIPT || AETHER_COUNTER_CLICKS || AETHER_DRAWABLE_EVIDENCE
            print("settings resolved, automation denied")
            away = true
            let seconds = ProcessInfo.processInfo.environment["AETHER_AUDIT_SETTINGS_SECONDS"].flatMap(Double.init)
            DispatchQueue.main.asyncAfter(deadline: .now() + (seconds ?? 0.5)) { [weak self] in self?.settingsLeft() }
            #else
            guard NSWorkspace.shared.open(url) else { return false }
            print("settings opened")
            away = true
            #endif
            return true
        }
        #if AETHER_APP_SCRIPT || AETHER_COUNTER_CLICKS || AETHER_DRAWABLE_EVIDENCE
        print("settings refused without a click")
        return false
        #else
        if let declinedAt = settingsDeclinedAt,
           CACurrentMediaTime() - declinedAt < settingsDeclineCooldown {
            print("settings refused during cooldown")
            return false
        }
        toast?.removeFromSuperview()
        toast = nil
        let alert = NSAlert()
        alert.messageText = "Abrir os Ajustes do Aether?"
        if kind == "all_files" {
            alert.informativeText = "O aplicativo pediu para abrir o ajuste de acesso a todos os arquivos no Aether Settings. Nenhuma permissão é concedida automaticamente."
        } else if kind == "install_packages" {
            alert.informativeText = "O aplicativo pediu para abrir o ajuste de instalar apps desconhecidos no Aether Settings. Nenhuma permissão é concedida automaticamente."
        } else {
            alert.informativeText = "O aplicativo pediu para abrir os ajustes dele no Aether Settings. Nenhuma permissão é concedida automaticamente."
        }
        // A key typed for the app must not answer.
        alert.addButton(withTitle: "Abrir Ajustes").keyEquivalent = ""
        alert.addButton(withTitle: "Agora não").keyEquivalent = ""
        alert.beginSheetModal(for: window) { [weak self] response in
            guard let self, !self.ending else { return }
            if response == .alertFirstButtonReturn {
                self.settingsDeclinedAt = nil
                if NSWorkspace.shared.open(url) {
                    self.away = true
                    print("settings opened after consent")
                } else {
                    self.sendSettingsLeft()
                    print("settings open failed after consent")
                }
            } else {
                self.settingsDeclinedAt = CACurrentMediaTime()
                self.sendSettingsLeft()
                print("settings prompt declined")
            }
        }
        print("settings prompt shown")
        return true
        #endif
    }

    private func askPermission(_ fields: [String]) -> Bool {
        guard !closing, last > 0, fields.count == 4, let window, window.attachedSheet == nil,
              let source = actionSource, !source.isCancelled else { return false }
        toast?.removeFromSuperview()
        toast = nil
        let view = window.contentView as? AndroidContent
        let clicked = view?.click.consume() == true
        let alert = NSAlert()
        alert.messageText = "Permitir que “\(fields[1])” \(fields[2])?"
        alert.informativeText = (fields[3] == "1" ? "" : "O Aether ainda não entrega este recurso aos apps. ")
            + (fields[0] == "1" ? "A resposta fica salva e pode ser mudada no Aether Settings."
               : fields[0] == "2" ? "A resposta positiva fica salva com a conta."
                                : "A resposta vale só enquanto o app estiver aberto.")
        // A key typed for the app must not answer.
        alert.addButton(withTitle: "Permitir").keyEquivalent = ""
        alert.addButton(withTitle: "Não permitir").keyEquivalent = ""
        alert.beginSheetModal(for: window) { [weak self] response in
            guard let self, !self.ending, let channel = self.actionSource, !channel.isCancelled else { return }
            var answer: UInt8 = response == .alertFirstButtonReturn ? 1 : response == .alertSecondButtonReturn ? 2 : 0
            if clicked && answer == 1 { view?.click.release() }
            if send(Int32(channel.handle), &answer, 1, MSG_DONTWAIT) != 1 { channel.cancel() }
            print("permission prompt answered \(answer)")
        }
        print("permission prompt shown")
        #if AETHER_APP_SCRIPT || AETHER_COUNTER_CLICKS || AETHER_DRAWABLE_EVIDENCE
        // The audit answers only what its caller names, and otherwise leaves.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) {
            guard window.attachedSheet === alert.window else { return }
            switch ProcessInfo.processInfo.environment["AETHER_AUDIT_PERMISSION"] {
            case "allow": window.endSheet(alert.window, returnCode: .alertFirstButtonReturn)
            case "deny": window.endSheet(alert.window, returnCode: .alertSecondButtonReturn)
            default: window.endSheet(alert.window, returnCode: .cancel)
            }
        }
        #endif
        return true
    }

    /// The user says which account the app gets. The app never sees the others.
    private func chooseAccount(_ fields: [String]) -> Bool {
        guard !closing, last > 0, fields.count > 1, let window, window.attachedSheet == nil,
              let source = actionSource, !source.isCancelled else { return false }
        toast?.removeFromSuperview()
        toast = nil
        let view = window.contentView as? AndroidContent
        _ = view?.click.consume()
        let alert = NSAlert()
        alert.messageText = "Escolha uma conta para “\(fields[0])”"
        alert.informativeText = "O app passa a ver a conta escolhida. Uma conta nova abre a tela de login."
        // A key typed for the app must not answer.
        alert.addButton(withTitle: "Continuar").keyEquivalent = ""
        alert.addButton(withTitle: "Cancelar").keyEquivalent = ""
        let menu = NSPopUpButton(frame: NSRect(x: 0, y: 0, width: 300, height: 26))
        // Two labels may be equal, and `addItem` would keep only one.
        for label in fields.dropFirst() {
            menu.menu?.addItem(NSMenuItem(title: label, action: nil, keyEquivalent: ""))
        }
        guard menu.numberOfItems == fields.count - 1 else { return false }
        menu.selectItem(at: 0)
        alert.accessoryView = menu
        alert.beginSheetModal(for: window) { [weak self] response in
            guard let self, !self.ending, let channel = self.actionSource, !channel.isCancelled else { return }
            let chosen = response == .alertFirstButtonReturn && menu.indexOfSelectedItem >= 0
            var choice = (chosen ? UInt16(menu.indexOfSelectedItem) : UInt16.max).bigEndian
            if send(Int32(channel.handle), &choice, 2, MSG_DONTWAIT) != 2 { channel.cancel() }
            print("account picker answered \(chosen)")
        }
        print("account picker shown choices=\(menu.numberOfItems)")
        #if AETHER_APP_SCRIPT || AETHER_COUNTER_CLICKS || AETHER_DRAWABLE_EVIDENCE
        // The audit only chooses an account that its caller names.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) {
            guard window.attachedSheet === alert.window else { return }
            // The first of the names that is there.
            let names = ProcessInfo.processInfo.environment["AETHER_AUDIT_ACCOUNT"]?.split(separator: ",") ?? []
            let place = names.lazy.compactMap { name in
                menu.itemTitles.firstIndex { $0.hasPrefix("\(name) (") }
            }.first
            if let place { menu.selectItem(at: place) }
            window.endSheet(alert.window, returnCode: place == nil ? .cancel : .alertFirstButtonReturn)
        }
        #endif
        return true
    }

    /// The user chooses the file. Its path goes back to the authority alone.
    private func chooseDocument(_ fields: [String], saving: Bool, over window: NSWindow) -> Bool {
        let reply = { [weak self] (path: String?) in
            guard let self, !self.ending, let channel = self.actionSource, !channel.isCancelled else { return }
            var answer: [UInt8] = [0]
            if let bytes = path.map({ Array($0.utf8) }), bytes.count <= 1024 { answer = [1] + bytes }
            if send(Int32(channel.handle), answer, answer.count, MSG_DONTWAIT) != answer.count { channel.cancel() }
            print("document panel answered \(answer[0] == 1 ? "file" : "nothing")")
        }
        let kinds = (saving ? [fields[0]] : fields).compactMap { type -> UTType? in
            switch type {
            case "text/*": return .text
            case "image/*": return .image
            case "audio/*": return .audio
            case "video/*": return .movie
            default: return UTType(mimeType: type)
            }
        }
        #if AETHER_APP_SCRIPT || AETHER_COUNTER_CLICKS || AETHER_DRAWABLE_EVIDENCE
        // No panel opens in an audit. The caller names the file it answers.
        let path = ProcessInfo.processInfo.environment[saving ? "AETHER_AUDIT_SAVE" : "AETHER_AUDIT_OPEN"]
        print("document panel \(saving ? "save" : "open") types=\(kinds.count) name=\(saving && fields.count > 1)")
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) { reply(path) }
        #else
        let finish = { (response: NSApplication.ModalResponse, panel: NSSavePanel) in
            reply(response == .OK ? panel.url?.path : nil)
        }
        if saving {
            let panel = NSSavePanel()
            if fields.count > 1, !fields[1].isEmpty { panel.nameFieldStringValue = fields[1] }
            // The app chose the name. Only suggest the type.
            panel.allowedContentTypes = kinds
            panel.allowsOtherFileTypes = true
            panel.isExtensionHidden = false
            panel.beginSheetModal(for: window) { finish($0, panel) }
        } else {
            let panel = NSOpenPanel()
            panel.canChooseDirectories = false
            panel.allowsMultipleSelection = false
            // An unknown type must not hide every file.
            if kinds.count == fields.count { panel.allowedContentTypes = kinds }
            panel.beginSheetModal(for: window) { finish($0, panel) }
        }
        print("document panel shown")
        #endif
        return true
    }

    private func observe() {
        signal(SIGPIPE, SIG_IGN)
        // AppKit runs a nested tracking loop while the resize handle is held.
        // Schedule exactly one read there and re-arm after consuming a packet.
        let input = DispatchSource.makeReadSource(fileDescriptor: channel, queue: .global(qos: .userInteractive))
        input.setEventHandler { [weak self] in
            input.suspend()
            RunLoop.main.perform(inModes: [.common]) { [weak self] in
                MainActor.assumeIsolated { self?.receive() }
                input.resume()
            }
        }
        source = input
        input.resume()
        awaitFirstFrame()
    }

    /// A display that is off, a locked session and a window behind others
    /// present nothing, whatever the app draws. The app waits for the user instead of being closed.
    private func awaitFirstFrame() {
        DispatchQueue.main.asyncAfter(deadline: .now() + 60) { [weak self] in
            guard let self, last == 0, !ending else { return }
            if dark || awaitingVisible || Self.screenLocked { awaitFirstFrame() } else { finish(false) }
        }
    }

    private static var screenLocked: Bool {
        let session = CGSessionCopyCurrentDictionary() as? [String: Any]
        return session?["CGSSessionScreenIsLocked"] as? Bool == true
    }

    // RGBX padding is not alpha. For an admitted premultiplied RGBA base
    // over black wallpaper the exact same RGB samples are the final color.
    // Read the producer's shared allocation directly, with no image
    // provider, CPU pixel conversion, or intermediate texture.
    static let presentationKernel = """
        #include <metal_stdlib>
        using namespace metal;
        kernel void present_rgbx(device const uchar4 *pixels [[buffer(0)]],
                                 device const uchar4 *panel [[buffer(1)]],
                                 constant float4 &pose [[buffer(2)]],
                                 constant int2 &size [[buffer(3)]],
                                 constant float &dim [[buffer(4)]],
                                 device const uchar4 *over0 [[buffer(5)]],
                                 device const uchar4 *over1 [[buffer(6)]],
                                 device const uchar4 *over2 [[buffer(7)]],
                                 device const uchar4 *over3 [[buffer(8)]],
                                 device const uchar4 *over4 [[buffer(9)]],
                                 device const uchar4 *over5 [[buffer(10)]],
                                 constant float4 *poses [[buffer(11)]],
                                 constant int2 *sizes [[buffer(12)]],
                                 constant float &least [[buffer(14)]],
                                 texture2d<float, access::write> target [[texture(0)]],
                                 uint2 index [[thread_position_in_grid]]) {
            uint w = target.get_width();
            if (index.x >= w || index.y >= target.get_height()) return;
            float4 base = float4(pixels[index.y * ((w + 3u) & ~3u) + index.x]) / 255.0f;
            float3 rgb = base.rgb;
            // Clear only where a page of the app is behind.
            float a = max(base.a, least);
            if (pose.w > 0) {
                rgb *= 1.0f - dim; a = 1.0f - (1.0f - a) * (1.0f - dim);
                // The pose is in Canvas pixels, at the app's own scale.
                float2 canvas = float2(index) + 0.5f;
                int2 p = int2(floor((canvas - pose.xy) / pose.z));
                if (all(p >= int2(0)) && all(p < size)) {
                    float4 rgba = float4(panel[p.y * ((size.x+3)&~3) + p.x]) / 255.0f;
                    rgb = rgba.rgb * pose.w + rgb * (1.0f - rgba.a * pose.w); a = 1.0f - (1.0f - a) * (1.0f - rgba.a * pose.w);
                }
            }
            // A slot has no scale. What exceeds one darkens everything below.
            device const uchar4 *over[6] = {over0, over1, over2, over3, over4, over5};
            for (int i = 0; i < 6; i++) {
                if (poses[i].w <= 0) continue;
                rgb *= 2.0f - poses[i].z; a = 1.0f - (1.0f - a) * (2.0f - poses[i].z);
                float2 canvas = float2(index) + 0.5f;
                int2 p = int2(floor(canvas - poses[i].xy));
                if (all(p >= int2(0)) && all(p < sizes[i])) {
                    float4 rgba = float4(over[i][p.y * ((sizes[i].x+3)&~3) + p.x]) / 255.0f;
                    rgb = rgba.rgb * poses[i].w + rgb * (1.0f - rgba.a * poses[i].w); a = 1.0f - (1.0f - a) * (1.0f - rgba.a * poses[i].w);
                }
            }
            target.write(float4(rgb, a), index);
        }

        kernel void present_iosurface(texture2d<float, access::read> baseTex [[texture(1)]],
                                      device const uchar4 *panel [[buffer(1)]],
                                      constant float4 &pose [[buffer(2)]],
                                      constant int2 &size [[buffer(3)]],
                                      constant float &dim [[buffer(4)]],
                                      device const uchar4 *over0 [[buffer(5)]],
                                      device const uchar4 *over1 [[buffer(6)]],
                                      device const uchar4 *over2 [[buffer(7)]],
                                      device const uchar4 *over3 [[buffer(8)]],
                                      device const uchar4 *over4 [[buffer(9)]],
                                      device const uchar4 *over5 [[buffer(10)]],
                                      constant float4 *poses [[buffer(11)]],
                                      constant int2 *sizes [[buffer(12)]],
                                      constant uint &opaque [[buffer(13)]],
                                      constant float &least [[buffer(14)]],
                                      texture2d<float, access::write> target [[texture(0)]],
                                      uint2 index [[thread_position_in_grid]]) {
            uint w = target.get_width();
            uint h = target.get_height();
            if (index.x >= w || index.y >= h) return;
            // OpenGL bottom-up IOSurface flipped directly in GPU hardware (zero CPU flip).
            // Premultiplied RGBA over black wallpaper matches present_rgbx identically.
            float4 src = baseTex.read(uint2(index.x, h - 1u - index.y));
            float3 rgb = src.rgb;
            float a = opaque ? 1.0f : max(src.a, least);
            if (pose.w > 0) {
                rgb *= 1.0f - dim; a = 1.0f - (1.0f - a) * (1.0f - dim);
                float2 canvas = float2(index) + 0.5f;
                int2 p = int2(floor((canvas - pose.xy) / pose.z));
                if (all(p >= int2(0)) && all(p < size)) {
                    float4 rgba = float4(panel[p.y * ((size.x+3)&~3) + p.x]) / 255.0f;
                    rgb = rgba.rgb * pose.w + rgb * (1.0f - rgba.a * pose.w); a = 1.0f - (1.0f - a) * (1.0f - rgba.a * pose.w);
                }
            }
            device const uchar4 *over[6] = {over0, over1, over2, over3, over4, over5};
            for (int i = 0; i < 6; i++) {
                if (poses[i].w <= 0) continue;
                rgb *= 2.0f - poses[i].z; a = 1.0f - (1.0f - a) * (2.0f - poses[i].z);
                float2 canvas = float2(index) + 0.5f;
                int2 p = int2(floor(canvas - poses[i].xy));
                if (all(p >= int2(0)) && all(p < sizes[i])) {
                    float4 rgba = float4(over[i][p.y * ((sizes[i].x+3)&~3) + p.x]) / 255.0f;
                    rgb = rgba.rgb * poses[i].w + rgb * (1.0f - rgba.a * poses[i].w); a = 1.0f - (1.0f - a) * (1.0f - rgba.a * poses[i].w);
                }
            }
            target.write(float4(rgb, a), index);
        }

        // One layer of a frame that Core did not mix, as frame_reader.h has it.
        struct Layer {
            float4 frame, crop, color;
            int4 clip;
            float alpha, opaque;
            int picture; // below zero for a color
        };

        kernel void present_layers(array<texture2d<float>, 8> pictures [[texture(1)]],
                                   constant Layer *layers [[buffer(0)]],
                                   device const uchar4 *panel [[buffer(1)]],
                                   constant float4 &pose [[buffer(2)]],
                                   constant int2 &size [[buffer(3)]],
                                   constant float &dim [[buffer(4)]],
                                   device const uchar4 *over0 [[buffer(5)]],
                                   device const uchar4 *over1 [[buffer(6)]],
                                   device const uchar4 *over2 [[buffer(7)]],
                                   device const uchar4 *over3 [[buffer(8)]],
                                   device const uchar4 *over4 [[buffer(9)]],
                                   device const uchar4 *over5 [[buffer(10)]],
                                   constant float4 *poses [[buffer(11)]],
                                   constant int2 *sizes [[buffer(12)]],
                                   constant int &count [[buffer(13)]],
                                   constant float &least [[buffer(14)]],
                                   texture2d<float, access::write> target [[texture(0)]],
                                   uint2 index [[thread_position_in_grid]]) {
            constexpr sampler smooth(coord::pixel, filter::linear, address::clamp_to_edge);
            if (index.x >= target.get_width() || index.y >= target.get_height()) return;
            float2 at = float2(index) + 0.5f;
            float3 rgb = 0;
            float a = least;
            for (int i = 0; i < count; i++) {
                constant Layer &l = layers[i];
                if (any(int2(index) < l.clip.xy) || any(int2(index) >= l.clip.zw)) continue;
                float4 texel = l.color;
                if (l.picture >= 0) {
                    float2 extent = l.crop.zw - l.crop.xy, edge = min(0.5f, extent / 2);
                    float2 p = l.crop.xy + (at - l.frame.xy) * extent / (l.frame.zw - l.frame.xy);
                    p = clamp(p, l.crop.xy + edge, l.crop.zw - edge);
                    // The rows of a picture start at the bottom.
                    p.y = float(pictures[l.picture].get_height()) - p.y;
                    texel = pictures[l.picture].sample(smooth, p, level(0));
                    texel.a = max(texel.a, l.opaque);
                }
                rgb = texel.rgb * l.alpha + rgb * (1.0f - texel.a * l.alpha);
                a = 1.0f - (1.0f - a) * (1.0f - texel.a * l.alpha);
            }
            if (pose.w > 0) {
                rgb *= 1.0f - dim; a = 1.0f - (1.0f - a) * (1.0f - dim);
                float2 canvas = float2(index) + 0.5f;
                int2 p = int2(floor((canvas - pose.xy) / pose.z));
                if (all(p >= int2(0)) && all(p < size)) {
                    float4 rgba = float4(panel[p.y * ((size.x+3)&~3) + p.x]) / 255.0f;
                    rgb = rgba.rgb * pose.w + rgb * (1.0f - rgba.a * pose.w); a = 1.0f - (1.0f - a) * (1.0f - rgba.a * pose.w);
                }
            }
            device const uchar4 *over[6] = {over0, over1, over2, over3, over4, over5};
            for (int i = 0; i < 6; i++) {
                if (poses[i].w <= 0) continue;
                rgb *= 2.0f - poses[i].z; a = 1.0f - (1.0f - a) * (2.0f - poses[i].z);
                float2 canvas = float2(index) + 0.5f;
                int2 p = int2(floor(canvas - poses[i].xy));
                if (all(p >= int2(0)) && all(p < sizes[i])) {
                    float4 rgba = float4(over[i][p.y * ((sizes[i].x+3)&~3) + p.x]) / 255.0f;
                    rgb = rgba.rgb * poses[i].w + rgb * (1.0f - rgba.a * poses[i].w); a = 1.0f - (1.0f - a) * (1.0f - rgba.a * poses[i].w);
                }
            }
            target.write(float4(rgb, a), index);
        }
        """

    private func prepareRenderer() -> Bool {
        guard let gpu = MTLCreateSystemDefaultDevice(), let commands = gpu.makeCommandQueue() else { return false }
        queue = commands
        do {
            let library = try gpu.makeLibrary(source: Self.presentationKernel, options: nil)
            guard let kernel = library.makeFunction(name: "present_rgbx"),
                  let iosKernel = library.makeFunction(name: "present_iosurface") else { return false }
            renderer = try gpu.makeComputePipelineState(function: kernel)
            iosRenderer = try gpu.makeComputePipelineState(function: iosKernel)
            self.library = library
            dummyBuffer = gpu.makeBuffer(length: 16, options: .storageModeShared)
        } catch { print(error); return false }
        if ProcessInfo.processInfo.environment["AETHER_IOSURFACE"] == "1" {
            iosRecv = aether_ios_init_receiver()
            if iosRecv == mach_port_t(MACH_PORT_NULL) { print("iosurface: no channel to the runtime"); return false }
            let input = DispatchSource.makeMachReceiveSource(port: iosRecv, queue: .main)
            input.setEventHandler { [weak self] in MainActor.assumeIsolated { _ = self?.drainIosSlots(waitFor: nil) } }
            iosSource = input
            input.resume()
        }
        return true
    }

    /// The name the installation shows in the Finder. Argument 3 identifies the
    /// app to this program and is never replaced by it.
    static var shownName: String {
        ProcessInfo.processInfo.environment["AETHER_PRESENTER_NAME"] ?? CommandLine.arguments[3]
    }

    private func prepareWindow() -> Bool {
        guard let gpu = queue?.device, renderer != nil else { return false }
        let w = NSWindow(contentRect: NSRect(origin: .zero, size: PresentationArea.opening),
                         styleMask: [.titled,.closable,.resizable,.miniaturizable], backing: .buffered, defer: false)
        w.isReleasedWhenClosed = false
        w.title = "Aether · " + Self.shownName + " (APK)"
        #if AETHER_KEY_SEQUENCE || AETHER_DRAWABLE_EVIDENCE || AETHER_PAIR || AETHER_COUNTER_CLICKS
        w.showAutomationWarning()
        w.title = "AUTOMÁTICO · NÃO CLICAR · " + CommandLine.arguments[3]
        #endif
        w.contentMinSize = NSSize(width: 220, height: 180)
        if let limit = PresentationArea.desktopExtent {
            w.contentMinSize = NSSize(width: 240, height: 240)
            w.contentMaxSize = NSSize(width: limit.x, height: limit.y)
        }
        w.collectionBehavior.insert(.fullScreenPrimary)
        w.delegate = self
        let output = CAMetalLayer()
        output.device = gpu
        output.contentsScale = w.backingScaleFactor
        output.pixelFormat = .bgra8Unorm
        output.colorspace = CGColorSpace(name: CGColorSpace.sRGB)
        output.framebufferOnly = false
        output.isOpaque = true
        if width > 0 { output.drawableSize = CGSize(width: width, height: height) }
        // AET-152: in a window the WindowServer composes whole surfaces, so a
        // drawable need not wait for the layer's own vsync (about 10 ms
        // instead of 32 to 49 from commit to glass). Full screen may scan
        // out directly and turns it back on to never tear.
        output.displaySyncEnabled = false
        #if AETHER_COUNTER_CLICKS
        // A/B control only, validated by the Core.
        if ProcessInfo.processInfo.environment["AETHER_TEST_DISPLAY_SYNC"] == "1" { output.displaySyncEnabled = true }
        print("layer display_sync=\(output.displaySyncEnabled ? 1 : 0) drawables=\(output.maximumDrawableCount)")
        #endif
        let view = AndroidContent(frame: w.contentLayoutRect)
        w.contentView = view
        w.makeFirstResponder(view)
        view.wantsLayer = true
        guard let backing = view.layer else { return false }
        backing.masksToBounds = true
        view.desktop = desktop
        if desktop {
            PresentationArea.desktopLayout(output, in: view.bounds, pixels: CGSize(width: width, height: height))
        } else {
            output.autoresizingMask = [.layerWidthSizable, .layerHeightSizable]
            PresentationArea.layout(output, in: view.bounds, waiting: false)
        }
        backing.addSublayer(output)
        window = w
        layer = output
        observePages()
        w.center()
        // Out of the way of the person who works on this Mac.
        if aside, let room = (w.screen ?? NSScreen.main)?.visibleFrame { w.setFrameOrigin(room.origin) }
        #if AETHER_PAIR
        let other = CommandLine.arguments[5] == "B"
        w.title = "AUTOMÁTICO · NÃO CLICAR · " + (other ? "B" : "A")
        w.setFrameOrigin(NSPoint(x: w.frame.minX + (other ? 180 : -180), y: w.frame.minY))
        #endif
        return true
    }

    private func showWindow(_ w: NSWindow) {
        w.makeKeyAndOrderFront(nil)
        #if AETHER_DRAWABLE_EVIDENCE || AETHER_APP_SCRIPT
        w.level = .floating
        #endif
        w.orderFrontRegardless()
        if !aside { NSApp.activate(ignoringOtherApps: true) }
        w.displayIfNeeded()
        print("window backing scale=\(w.backingScaleFactor)")
        CATransaction.flush()
        print("window=\(w.windowNumber) source=APK RGBX=\(width)x\(height)")
        fflush(stdout)
    }

    func windowWillStartLiveResize(_ notification: Notification) {
        interacted = true
    }

    func windowWillExitFullScreen(_ notification: Notification) {
        interacted = true
    }

    func windowDidFailToEnterFullScreen(_ window: NSWindow) { whole = false }

    func windowWillEnterFullScreen(_ notification: Notification) {
        interacted = true
        whole = true
        layer?.displaySyncEnabled = true
    }

    func windowDidExitFullScreen(_ notification: Notification) {
        whole = false
        #if AETHER_COUNTER_CLICKS
        if ProcessInfo.processInfo.environment["AETHER_TEST_DISPLAY_SYNC"] == "1" { return }
        #endif
        layer?.displaySyncEnabled = false
    }

    func windowDidChangeScreen(_ notification: Notification) {
        if desktop { windowDidResize(notification) }
    }

    func applicationDidChangeScreenParameters(_ notification: Notification) {
        if desktop { windowDidResize(notification) }
    }

    func windowDidEnterFullScreen(_ notification: Notification) {
        if desktop { windowDidResize(notification) }
    }

    private func positionFrame(_ layer: CALayer, in bounds: CGRect, waiting: Bool) {
        if desktop {
            PresentationArea.desktopLayout(layer, in: bounds, pixels: CGSize(width: width, height: height),
                                           scale: frameScale, waiting: waiting)
        } else {
            PresentationArea.layout(layer, in: bounds, waiting: waiting)
        }
        placePages()
    }

    func windowDidResize(_ notification: Notification) {
        if notification.name == NSWindow.didResizeNotification { keepSize() }
        guard let view = window?.contentView as? AndroidContent, let layer else { return }
        if desktop {
            requestedScale = PresentationArea.sampling(screen: window?.screen?.frame.size ?? view.bounds.size,
                                                       content: view.bounds.size)
        }
        positionFrame(layer, in: view.bounds, waiting: true)
        guard !closing, !closeDeferred, !ending else { return }
        view.cancel()
        view.presentedSize = nil
        guard width > 0, let target = desktop
            ? PresentationArea.desktopCanvas(view.bounds, limit: full, scale: requestedScale)
            : PresentationArea.canvas(for: view.bounds, full: full) else { return }
        requested = target
        #if AETHER_DRAWABLE_EVIDENCE
        if CommandLine.arguments[3] == "Layout", target != SIMD2(width, height),
           layer.frame == view.bounds, layer.contentsGravity == .resizeAspectFill,
           view.presentedSize == nil, last > 0 {
            print("layout covered=\(target.x)x\(target.y) awaiting receipt")
        }
        #endif
        // Send the first live size immediately. While WMS/Metal is busy,
        // replace only the waiting size. The receipt drains the newest one.
        requestLayout()
        if modal { publishGeometry() }
    }

    private func requestLayout() {
        guard last > 0, !ending, !closing, !closeDeferred, resizing == nil || modal, let size = requested,
              let view = window?.contentView as? AndroidContent,
              aside || window?.isKeyWindow == true else { return }
        requested = nil
        if size == SIMD2(width, height) {
            let scaleChanged = frameScale != requestedScale
            frameScale = requestedScale
            view.displayedScale = frameScale
            if let layer { positionFrame(layer, in: view.bounds, waiting: false) }
            view.presentedSize = CGSize(width: width, height: height)
            resizing = nil
            // Another Activity may still be about to take the size asked before.
            guard scaleChanged || (asked != nil && (asked != size || askedScale != requestedScale)) else { return }
        } else {
            resizing = size
        }
        asked = size
        askedScale = requestedScale
        print("resize requested=\(size.x)x\(size.y)")
        // Bit 15 is consumed by the host compositor, never by the app.
        let half: UInt64 = desktop && askedScale < PresentationArea.desktopScale ? 0x8000 : 0
        view.deliver?((8 << 32) | (UInt64(size.y) << 16) | half | UInt64(size.x))
    }

    /// The window takes the shape of the video that plays, with the area it
    /// had, and gets its own size back when the video leaves. A size the user
    /// chose since then stays.
    private func reshape(_ w: Int, _ h: Int) {
        guard let window, !ending, !closing, !window.styleMask.contains(.fullScreen) else { return }
        let now = window.contentLayoutRect.size
        let touched = shaped.map { abs($0.width - now.width) > 1 || abs($0.height - now.height) > 1 } ?? false
        if touched { shapeless = nil }
        guard w > 0, h > 0 else {
            if let shapeless, !touched { place(window, shapeless) }
            shaped = nil
            shapeless = nil
            return
        }
        guard !touched else { return }
        if shapeless == nil { shapeless = now }
        let room = (window.screen ?? NSScreen.main)?.visibleFrame.size ?? now
        let size = PresentationArea.shape(CGSize(width: w, height: h), area: shapeless ?? now,
                                          least: window.contentMinSize, room: room)
        place(window, size)
        shaped = window.contentLayoutRect.size
    }

    private func place(_ window: NSWindow, _ size: CGSize) {
        let old = window.frame
        var frame = window.frameRect(forContentRect: CGRect(origin: .zero, size: size))
        frame.origin = CGPoint(x: old.midX - frame.width / 2, y: old.midY - frame.height / 2)
        placing = true
        window.setFrame(window.constrainFrameRect(frame, to: window.screen), display: true)
        placing = false
    }

    /// Takes the registrations and removals that are waiting. The hub sends a
    /// surface before the first frame that names it, on another channel, so a
    /// frame can still have to wait for its own.
    private func drainIosSlots(waitFor target: IosKey?) -> MTLTexture? {
        guard iosRecv != mach_port_t(MACH_PORT_NULL), let gpu = queue?.device else { return nil }
        let deadline = CACurrentMediaTime() + 0.5
        while true {
            var surface: Unmanaged<IOSurfaceRef>?
            var meta = AetherIosMeta()
            let wanted = target != nil && iosTextures[target!] == nil
            let left = wanted ? max(0, deadline - CACurrentMediaTime()) : 0
            let got = aether_ios_recv_slot(iosRecv, Int32(left * 1000), &surface, &meta)
            if got == 0 { break }
            if got < 0 { iosRefused += 1; if iosRefused > 64 { break }; continue }
            let key = IosKey(token: meta.token, slot: meta.slot, gen: meta.gen)
            if got == 2 {
                // Whatever is on screen or in a command keeps its own texture.
                if iosTextures.removeValue(forKey: key) != nil { iosEvicted += 1 }
                continue
            }
            guard let surface = surface?.takeRetainedValue(), IOSurfaceGetWidth(surface) == Int(meta.width),
                  IOSurfaceGetHeight(surface) == Int(meta.height) else { iosRefused += 1; continue }
            let desc = MTLTextureDescriptor.texture2DDescriptor(
                pixelFormat: .bgra8Unorm, width: Int(meta.width), height: Int(meta.height), mipmapped: false)
            desc.usage = [.shaderRead]
            guard let tex = gpu.makeTexture(descriptor: desc, iosurface: surface, plane: 0) else { iosRefused += 1; continue }
            iosTextures[key] = tex
            iosImported += 1
        }
        return target.flatMap { iosTextures[$0] }
    }

    private func receive() {
        if ending { return }
        var number: Int64 = 0
        var meta = AetherPanel()
        var iosMeta = AetherIosurface()
        var scene = AetherLayers()
        let fd = aether_packet_layers(channel, producer, &number, &meta, &iosMeta, &scene)
        if fd == -4 { reshape(Int(number >> 16), Int(number & 65535)); return }
        if fd == -7 { prepareLayers(); return }
        if fd == -5 || fd == -6 {
            let received = CACurrentMediaTime()
            let size = SIMD2(Int(meta.width), Int(meta.height))
            let follows = pending != nil
            if size != SIMD2(width, height) {
                guard !follows else { finish(false); return }
                if let limit = PresentationArea.desktopExtent {
                    full = limit
                    guard (240...full.x).contains(size.x), (240...full.y).contains(size.y) else { finish(false); return }
                } else if last == 0 && resizing == nil {
                    full = size
                } else {
                    guard (240...full.x).contains(size.x), (240...full.y).contains(size.y) else { finish(false); return }
                }
                if desktop && size == asked { frameScale = askedScale }
                width = size.x
                height = size.y
                if desktop, let layer, let view = window?.contentView {
                    positionFrame(layer, in: view.bounds, waiting: true)
                }
                layer?.drawableSize = CGSize(width: width, height: height)
            }
            let picture = fd == -6 ? mixed(scene) : whole(iosMeta)
            guard number > next.last?.number ?? pending ?? last, !follows || takesNext, let picture else {
                print("iosurface: frame=\(number) without its surface known=\(picture != nil)")
                finish(false)
                return
            }
            iosFrames += 1
            if fd == -6 { mixedFrames += 1 }
            if last == 0 {
                let start = CACurrentMediaTime()
                guard window != nil || prepareWindow(), let window else { finish(false); return }
                showWindow(window)
                print("window_prepare_ms=\((CACurrentMediaTime() - start) * 1000)")
            }
            let mark = picture.textures.compactMap { $0.iosurface }.compactMap { surface in
                IOSurfaceCopyValue(surface, "aether.frame" as CFString).map { (surface, $0) }
            }
            if follows {
                next.append(Next(number: number, picture: picture, mark: mark, receivedAt: received))
                if retryLink != nil || awaitingVisible {
                    // The first one found no screen. Nobody misses it now.
                    retryLink?.invalidate()
                    retryLink = nil
                    awaitingVisible = false
                    overtake()
                }
                drawNext()
                return
            }
            pending = number
            retained = nil
            retainedIos = picture
            iosFrame = mark
            receivedAt = received
            drawIos(picture, number, attempts: 8)
            return
        }
        guard fd >= 0 || fd == -3 else {
            if closing && fd == -2, let number = pending {
                revoked = true
                source?.cancel()
                print("revoked with frame=\(number) in flight")
                return
            }
            finish(closing && fd == -2); return
        }
        defer {
            if fd >= 0 { close(fd) }
            if meta.base_fd >= 0 { close(meta.base_fd) }
        }
        receivedAt = CACurrentMediaTime()
        if number >= 1 << 62 {
            let isModal = meta.base_frame != 0
            let slot = isModal ? 0 : Int((number >> 56) & 31)
            let serial = isModal ? number & ~(Int64(1) << 61) : number - Int64(slot) << 56
            guard pending == nil, last > 0, serial == panelSequence + 1 else { finish(false); return }
            if slot > 0 {
                guard slot <= overlays.count, retained != nil || retainedIos != nil else { finish(false); return }
                let at = slot - 1
                if fd == -3 && meta.alpha == 0 {
                    overlays[at] = nil
                    overlayPoses[at] = .zero
                    overlaySizes[at] = .zero
                } else {
                    guard abs(meta.x) <= 32768, abs(meta.y) <= 32768,
                          (1...2).contains(meta.scale), meta.alpha > 0, meta.alpha <= 1 else { finish(false); return }
                    if fd >= 0 {
                        overlaySizes[at] = SIMD2(meta.width, meta.height)
                        overlays[at] = mapPixels(fd, bytes: Int(((meta.width + 3) & ~3) * meta.height * 4))
                    }
                    guard overlays[at] != nil else { finish(false); return }
                    overlayPoses[at] = SIMD4(meta.x, meta.y, meta.scale, meta.alpha)
                }
                panelSequence = serial
                pending = number
                if let ios = retainedIos { drawIos(ios, number, attempts: 8) }
                else if let base = retained { draw(base, number, attempts: 8) }
                return
            }
            if isModal {
                guard Int64(meta.base_frame) == last else { finish(false); return }
                if meta.base_fd >= 0 {
                    guard !modal, panel == nil,
                          aether_base_size(meta.base_fd, Int32(width), Int32(height)) != 0,
                          let base = mapPixels(meta.base_fd, bytes: ((width+3) & ~3) * height * 4)
                    else { finish(false); return }
                    retained = base
                    retainedIos = nil
                } else if !modal { finish(false); return }
                // A geometry-only packet for the same base keeps the
                // existing modal allocation. Alpha zero still withdraws it.
                modal = fd >= 0 || (fd == -3 && meta.alpha > 0)
                dim = meta.dim
            } else if modal || CommandLine.arguments[3] != "Input" { finish(false); return }
            guard retained != nil || retainedIos != nil else { finish(false); return }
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
            panelSequence = serial
            pending = number
            if let ios = retainedIos { drawIos(ios, number, attempts: 8) }
            else if let base = retained { draw(base, number, attempts: 8) }
            return
        }
        let start = CACurrentMediaTime()
        let size = SIMD2(Int(meta.width), Int(meta.height))
        if size != SIMD2(width, height) {
            // A desktop Activity starts inside the display. Only a legacy
            // fullscreen capture can infer the limit from its first frame.
            if let limit = PresentationArea.desktopExtent {
                full = limit
                guard (240...full.x).contains(size.x), (240...full.y).contains(size.y) else { finish(false); return }
            } else if last == 0 && resizing == nil {
                full = size
            } else {
                guard (240...full.x).contains(size.x), (240...full.y).contains(size.y) else { finish(false); return }
            }
            if desktop && size == asked { frameScale = askedScale }
            width = size.x
            height = size.y
            if desktop, let layer, let view = window?.contentView {
                positionFrame(layer, in: view.bounds, waiting: true)
            }
            layer?.drawableSize = CGSize(width: width, height: height)
        }
        guard number > last, pending == nil, let frame = mapPixels(fd, bytes: ((width+3) & ~3) * height * 4) else {
            finish(false); return
        }
        mapTotal += CACurrentMediaTime() - start
        if last == 0 {
            let start = CACurrentMediaTime()
            guard window != nil || prepareWindow(), let window else { finish(false); return }
            showWindow(window)
            print("window_prepare_ms=\((CACurrentMediaTime() - start) * 1000)")
        }
        pending = number
        retained = frame
        retainedIos = nil
        memoryFrames += 1
        if desktop, let backing = window?.contentView?.layer {
            // The granted RGBA base is already mapped read-only and complete.
            // Sample a few background pixels before the receipt releases it.
            // No texture readback or reuse of a previous frame's mapping.
            let stride = (width + 3) & ~3
            let bytes = frame.contents().assumingMemoryBound(to: UInt8.self)
            let colors = (1...5).map { row -> UInt32 in
                let i = (stride * (height * row / 6) + width - 4) * 4
                return UInt32(bytes[i]) << 16 | UInt32(bytes[i+1]) << 8 | UInt32(bytes[i+2])
            }
            let rgb = colors.sorted()[2]
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            backing.backgroundColor = NSColor(srgbRed: CGFloat(rgb >> 16) / 255,
                green: CGFloat((rgb >> 8) & 255) / 255, blue: CGFloat(rgb & 255) / 255, alpha: 1).cgColor
            CATransaction.commit()
        }
        #if AETHER_DRAWABLE_EVIDENCE
        if last == 0, let window { exerciseBeforePresentation(window) }
        #endif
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

    private func encode(_ frame: MTLBuffer, _ command: MTLCommandBuffer, _ drawable: CAMetalDrawable) -> Bool {
        guard let renderer, let encoder = command.makeComputeCommandEncoder(),
              drawable.texture.width == width, drawable.texture.height == height else { return false }
        encoder.setComputePipelineState(renderer)
        encoder.setBuffer(frame, offset: 0, index: 0)
        encoder.setBuffer(panel ?? frame, offset: 0, index: 1)
        encoder.setBytes(&geometry, length: 16, index: 2)
        encoder.setBytes(&dimensions, length: 8, index: 3)
        encoder.setBytes(&dim, length: 4, index: 4)
        for (at, overlay) in overlays.enumerated() {
            encoder.setBuffer(overlay ?? frame, offset: 0, index: 5 + at)
        }
        encoder.setBytes(overlayPoses, length: 16 * overlays.count, index: 5 + overlays.count)
        encoder.setBytes(overlaySizes, length: 8 * overlays.count, index: 6 + overlays.count)
        encoder.setBytes(&least, length: 4, index: 14)
        encoder.setTexture(drawable.texture, index: 0)
        encoder.dispatchThreads(MTLSize(width: width, height: height, depth: 1),
                                threadsPerThreadgroup: MTLSize(width: renderer.threadExecutionWidth, height: 4, depth: 1))
        encoder.endEncoding()
        return true
    }

    private func encodeActiveBase(_ command: MTLCommandBuffer, _ drawable: CAMetalDrawable) -> Bool {
        if let ios = retainedIos { return encodeIos(ios, command, drawable) }
        if let frame = retained { return encode(frame, command, drawable) }
        return false
    }

    private func texture(_ token: UInt64, _ slot: UInt32, _ gen: UInt32) -> MTLTexture? {
        let key = IosKey(token: token, slot: slot, gen: gen)
        return iosTextures[key] ?? drainIosSlots(waitFor: key)
    }

    /// The one picture of a frame, of its very size.
    private func whole(_ meta: AetherIosurface) -> Picture? {
        guard let texture = texture(meta.token, meta.slot, meta.gen),
              texture.width == width, texture.height == height else { return nil }
        return Picture(textures: [texture], opaque: meta.opaque != 0)
    }

    /// Core mixes until this window can. The first time on a Mac this takes
    /// hundreds of milliseconds, so the main thread goes on without it.
    private func prepareLayers() {
        if layerRenderer != nil { mixes(); return }
        guard !preparingLayers, let library, let gpu = queue?.device else { return }
        preparingLayers = true
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            let start = CACurrentMediaTime()
            let made = library.makeFunction(name: "present_layers").flatMap { try? gpu.makeComputePipelineState(function: $0) }
            let took = (CACurrentMediaTime() - start) * 1000
            RunLoop.main.perform(inModes: [.common]) {
                MainActor.assumeIsolated {
                    guard let self, !self.ending else { return }
                    print("layers: ready=\(made != nil) pipeline_ms=\(took)")
                    self.layerRenderer = made
                    if made != nil { self.mixes() }
                }
            }
        }
    }

    private func mixes() {
        guard !ending, !revoked else { return }
        var packet = (Int64.min | (11 << 32)).littleEndian
        if write(channel, &packet, 8) != 8 { finish(false) }
    }

    /// The layers of a frame that this window mixes. All of them are here, and
    /// no crop leaves its picture, or there is no frame.
    private func mixed(_ scene: AetherLayers) -> Picture? {
        guard layerRenderer != nil else { return nil }
        var picture = Picture(textures: [])
        let wire = withUnsafeBytes(of: scene.layer) { Array($0.bindMemory(to: AetherLayer.self).prefix(Int(scene.count))) }
        for one in wire {
            var at: Int32 = -1
            if one.flags & AETHER_LAYER_COLOR == 0 {
                guard let texture = texture(one.token, one.slot, one.gen),
                      one.crop.2 <= texture.width, one.crop.3 <= texture.height else { return nil }
                at = Int32(picture.textures.firstIndex { $0 === texture } ?? picture.textures.count)
                if Int(at) == picture.textures.count { picture.textures.append(texture) }
            }
            picture.layers.append(Layer(one, picture: at))
        }
        return picture
    }

    private func encodeIos(_ picture: Picture, _ command: MTLCommandBuffer, _ drawable: CAMetalDrawable) -> Bool {
        let layers = picture.layers
        guard let iosRenderer = layers.isEmpty ? iosRenderer : layerRenderer, let dummy = dummyBuffer,
              let encoder = command.makeComputeCommandEncoder(),
              drawable.texture.width == width, drawable.texture.height == height else { return false }
        encoder.setComputePipelineState(iosRenderer)
        var last = Int32(layers.isEmpty ? (picture.opaque ? 1 : 0) : layers.count)
        if !layers.isEmpty { encoder.setBytes(layers, length: MemoryLayout<Layer>.stride * layers.count, index: 0) }
        for (at, texture) in picture.textures.enumerated() { encoder.setTexture(texture, index: 1 + at) }
        encoder.setBuffer(panel ?? dummy, offset: 0, index: 1)
        encoder.setBytes(&geometry, length: 16, index: 2)
        encoder.setBytes(&dimensions, length: 8, index: 3)
        encoder.setBytes(&dim, length: 4, index: 4)
        for (at, overlay) in overlays.enumerated() {
            encoder.setBuffer(overlay ?? dummy, offset: 0, index: 5 + at)
        }
        encoder.setBytes(overlayPoses, length: 16 * overlays.count, index: 5 + overlays.count)
        encoder.setBytes(overlaySizes, length: 8 * overlays.count, index: 6 + overlays.count)
        encoder.setBytes(&last, length: 4, index: 13)
        encoder.setBytes(&least, length: 4, index: 14)
        encoder.setTexture(drawable.texture, index: 0)
        encoder.dispatchThreads(MTLSize(width: width, height: height, depth: 1),
                                threadsPerThreadgroup: MTLSize(width: iosRenderer.threadExecutionWidth, height: 4, depth: 1))
        encoder.endEncoding()
        return true
    }

    private func drawIos(_ picture: Picture, _ current: Int64, attempts: Int) {
        guard !ending, pending == current || next.first?.number == current, let layer,
              let command = queue?.makeCommandBuffer(),
              let drawable = layer.nextDrawable() else { finish(false); return }
        guard encodeIos(picture, command, drawable) else { finish(false); return }
        #if AETHER_DRAWABLE_EVIDENCE
        guard evidence.encode(command, drawable.texture) else { finish(false); return }
        #endif
        #if AETHER_COUNTER_CLICKS
        guard clicks.encode(command, drawable.texture) else { finish(false); return }
        #endif
        if pending == current { receipt = DisplayReceipt() }
        // Only a first attempt that nothing was presented before says what the
        // rest did.
        let alone = pending == current && attempts == 8 && warmLink == nil && warmFlying == 0 && last > 0
        let rest = alone && drawnAt <= shownAt ? CACurrentMediaTime() - shownAt : nil
        drawable.addPresentedHandler { [weak self] result in
            let when = result.presentedTime
            RunLoop.main.perform(inModes: [.common]) { [weak self] in
                MainActor.assumeIsolated {
                    self?.learn(rest, shown: when > 0)
                    self?.observe(.display(when), current, attempts)
                }
            }
        }
        drawnAt = CACurrentMediaTime()
        command.addCompletedHandler { [weak self] result in
            let success = result.status == .completed
            RunLoop.main.perform(inModes: [.common]) { [weak self] in
                MainActor.assumeIsolated {
                    if success { self?.announceRead(current) }
                    self?.observe(.gpu(success), current, attempts)
                }
            }
        }
        command.present(drawable)
        #if AETHER_COUNTER_CLICKS
        submitTime = CACurrentMediaTime()
        #endif
        command.commit()
    }

    /// Only a plain window goes on before its receipt. What is drawn over it
    /// or changes its size waits for a quiet one, as does the first frame.
    private var takesNext: Bool {
        announced == next.last?.number ?? pending && next.count < 2 && !modal && panel == nil
    }

    /// Tells the producer that nothing reads the picture before this one. It
    /// is no receipt: the frame still waits for the screen.
    private func announceRead(_ number: Int64) {
        #if !AETHER_DRAWABLE_EVIDENCE && (AETHER_APP_SCRIPT || !AETHER_COUNTER_CLICKS)
        guard !ending, !closing, !revoked, last > 0, number < 1 << 61, warmFlying == 0,
              number == pending || next.contains(where: { $0.number == number }),
              announced.map({ number > $0 }) ?? true, retainedIos != nil else { return }
        announced = number
        var packet = (1 << 61 | number).littleEndian
        if write(channel, &packet, 8) != 8 { finish(false) }
        #endif
    }

    private var refreshRate: Double {
        Double(max(window?.screen?.maximumFramesPerSecond ?? 60, 1))
    }

    /// Of two frames drawn in one refresh only the later one is shown. So the
    /// next waits for the first refresh after the drawing before it.
    private var untilRefresh: Double {
        let rate = refreshRate
        return shownAt + ((drawnAt - shownAt) * rate).rounded(.up) / rate - CACurrentMediaTime()
    }

    /// Draws the frame after the pending one, once its refresh has come.
    private func drawNext() {
        guard !ending, let first = next.first, !first.drawn else { return }
        let wait = untilRefresh
        if wait > 0 {
            DispatchQueue.main.asyncAfter(deadline: .now() + wait) { [weak self] in self?.drawNext() }
            return
        }
        next[0].drawn = true
        draw(first)
    }

    private func draw(_ frame: Next) {
        retained = nil
        retainedIos = frame.picture
        drawIos(frame.picture, frame.number, attempts: 8)
    }

    /// The frame after the pending one takes its place, and the one after
    /// that can be drawn. An answer that came early counts after this turn, so
    /// that a chain of them does not nest.
    private func promote() {
        guard !next.isEmpty else { return }
        let first = next.removeFirst()
        pending = first.number
        receipt = first.receipt
        iosFrame = first.mark
        receivedAt = first.receivedAt
        if !first.drawn { draw(first) }
        drawNext()
        guard first.decision != .wait else { return }
        RunLoop.main.perform(inModes: [.common]) { [weak self] in
            MainActor.assumeIsolated {
                guard let self, !self.ending, self.pending == first.number else { return }
                self.decide(first.decision, first.number, first.attempts)
            }
        }
    }

    /// The pending frame never reached the screen, and a newer one will.
    private func overtake() {
        guard let number = pending else { finish(false); return }
        print("drawable overtaken frame=\(number)")
        overtaken.append(number)
        promote()
    }

    private func draw(_ frame: MTLBuffer, _ current: Int64, attempts: Int) {
        #if AETHER_COUNTER_CLICKS
        let drawing = CACurrentMediaTime()
        #endif
        guard !ending, pending == current, let layer,
              let command = queue?.makeCommandBuffer(),
              let drawable = layer.nextDrawable() else { finish(false); return }
        #if AETHER_COUNTER_CLICKS
        // Where a frame waits before its submission: mapping, or the drawable.
        print("draw id=\(current) mapped_us=\(Int((drawing - receivedAt) * 1e6)) drawable_us=\(Int((CACurrentMediaTime() - drawing) * 1e6))")
        #endif
        guard encode(frame, command, drawable) else { finish(false); return }
        #if AETHER_DRAWABLE_EVIDENCE
        guard evidence.encode(command, drawable.texture) else { finish(false); return }
        #endif
        #if AETHER_COUNTER_CLICKS
        guard clicks.encode(command, drawable.texture) else { finish(false); return }
        #endif
        receipt = DisplayReceipt()
        drawable.addPresentedHandler { [weak self] result in
            let when = result.presentedTime
            RunLoop.main.perform(inModes: [.common]) { [weak self] in
                MainActor.assumeIsolated { self?.observe(.display(when), current, attempts) }
            }
        }
        command.addCompletedHandler { [weak self] result in
            let success = result.status == .completed
            RunLoop.main.perform(inModes: [.common]) { [weak self] in
                MainActor.assumeIsolated { self?.observe(.gpu(success), current, attempts) }
            }
        }
        command.present(drawable)
        #if AETHER_COUNTER_CLICKS
        submitTime = CACurrentMediaTime()
        #endif
        command.commit()
    }

    private var receipt = DisplayReceipt()

    private func observe(_ signal: DisplayReceipt.Signal, _ number: Int64, _ attempts: Int) {
        guard !ending else { return }
        if let at = next.firstIndex(where: { $0.number == number }) {
            // It cannot answer before the one it follows.
            next[at].decision = next[at].receipt.accept(signal)
            next[at].attempts = attempts
            if next[at].decision == .fail { finish(false) }
            return
        }
        guard pending == number else { finish(false); return }
        decide(receipt.accept(signal), number, attempts)
    }

    private func decide(_ decision: DisplayReceipt.Decision, _ number: Int64, _ attempts: Int) {
        switch decision {
        case .wait: return
        case .dropped where !next.isEmpty: overtake()
        case .dropped:
            switch DropRetry.after(attempts, visible: window?.occlusionState.contains(.visible) == true, presented: last > 0, dark: dark) {
            case .retry(let left):
                print("drawable dropped frame=\(number)")
                deferFrame(left)
            case .awaitVisible:
                print("drawable dropped frame=\(number) occluded")
                remaining = last > 0 ? attempts : 8
                awaitingVisible = true
                withdrawCovered()
            case .fail: finish(false)
            }
        case .fail: finish(false)
        case .presented(let when):
            #if AETHER_DRAWABLE_EVIDENCE
            print("metal completed frame=\(number)")
            #endif
            presented(number, when)
        }
    }

    private func presented(_ number: Int64, _ when: TimeInterval) {
        if ending { return }
        guard when > 0, pending == number else { print("drawable time=\(when) pending=\(String(describing:pending))"); finish(false); return }
        for answered in overtaken + [number] where !revoked {
            var receipt = answered.littleEndian
            guard write(channel, &receipt, 8) == 8 else { finish(false); return }
        }
        overtaken = []
        #if AETHER_DRAWABLE_EVIDENCE
        evidence.confirm(number)
        if number >= 1 << 62 && geometry.w > 0 && !capturedPanel {
            evidence.panelDelta(geometry, dimensions)
            evidence.save("panel")
            capturedPanel = true
            #if AETHER_SELECTION
            if let window { selectionPresented(window) }
            #endif
        }
        #if AETHER_PAIR
        if last == 0 && CommandLine.arguments[5] == "A" {
            DispatchQueue.main.asyncAfter(deadline: .now() + 4.5) { [weak self] in self?.evidence.save("before") }
        }
        #endif
        #endif
        if number >= 1 << 62 {
            print("panel receipt=\(number - (1 << 62)) alpha=\(geometry.w) time=\(when)")
            pending = nil
            if revoked { finish(true); return }
            // A dialog holds the size of the Activity. Keep it usable.
            if modal { publishGeometry() }
            requestLayout()
            #if AETHER_APP_SCRIPT
            if !closing, let window {
                clicks.presented(window, frame: number, time: when, panel: modal && geometry.w > 0)
            }
            #endif
            return
        }
        // Every command with an earlier picture ran before this one, so the
        // producer can draw on those again.
        for (surface, frame) in iosFrame {
            IOSurfaceSetValue(surface, "aether.shown" as CFString, frame)
        }
        iosFrame = []
        shownAt = when
        #if AETHER_COUNTER_CLICKS
        let acknowledged = CACurrentMediaTime()
        print("frame id=\(number) received_ns=\(UInt64(receivedAt * 1e9)) submit_ns=\(UInt64(submitTime * 1e9)) presented_ns=\(UInt64(when * 1e9)) receipt_ns=\(UInt64(acknowledged * 1e9))")
        #endif
        displayed += 1
        #if AETHER_HOSTED_PRESENTATION
        if displayed == 1 { loading.end() }
        #endif
        let presentation = when - receivedAt
        if displayed == 1 && hold == -1 {
            print("startup pid=\(producer) frame=\(number) received=\(UInt64(receivedAt * 1e9)) presented=\(UInt64(when * 1e9))")
            DispatchQueue.main.asyncAfter(deadline: .now() + .seconds(10)) { [weak self] in
                guard let self, !ending, !closing else { return }
                print(interacted ? "bench idle interrupted" : "bench idle completed")
                window?.performClose(nil)
            }
        }
        if displayed == 1 { print("first_frame_ms=\(presentation * 1000)") }
        presentTotal += presentation
        print("presented=\(number) time=\(when)")
        fflush(stdout)
        #if AETHER_KEY_SEQUENCE
        if last == 0, let window {
            #if AETHER_SELECTION
            exerciseKeys(window)
            #else
            exerciseKeys(window) { [weak self] in
                #if AETHER_DRAWABLE_EVIDENCE
                self?.evidence.save("typed")
                #endif
            }
            #endif
        }
        #endif
        #if AETHER_PAIR
        if last == 0, let window { exercisePair(window, other: CommandLine.arguments[5] == "B") }
        #endif
        if last == 0 && !closeDeferred && hold > 0 {
            // A sheet disables the close button, and the time still ends.
            DispatchQueue.main.asyncAfter(deadline: .now() + .seconds(hold)) { [weak self] in
                if let self, let window { _ = windowShouldClose(window) }
            }
        }
        if resizing == SIMD2(width,height) {
            print("resize presented=\(width)x\(height) frame=\(number)")
            resizing = nil
            #if AETHER_DRAWABLE_EVIDENCE
            // Square, landscape and portrait at the app's whole width.
            if width == full.x && (height <= width || height == full.y) {
                evidence.save("size-\(width)x\(height)")
            }
            #endif
        }
        if last == 0, !closeDeferred, let view = window?.contentView as? AndroidContent {
            view.deliver = { [weak self] message in
                guard let self, !ending, !closing, last > 0 else { return }
                // Geometry can also come from AppKit during initial layout.
                // Mark real input without retaining its value or filtering it.
                if hold == -1 && message >> 32 != 8 { interacted = true }
                var packet = (message | (1 << 63)).littleEndian
                guard write(channel, &packet, 8) == 8 else { finish(false); return }
                // Only after the input left: a drawable can make this wait.
                if message >> 32 != 8 { warm() }
            }
        }
        last = number
        pending = nil
        if revoked { next.removeAll { !$0.drawn } }
        promote()
        if revoked {
            if pending == nil { finish(true) }
            return
        }
        if closeDeferred, let window {
            closeDeferred = false
            _ = windowShouldClose(window)
        } else {
            // AppKit can resize a visible window before the first Metal receipt.
            // Publish only the newest size once the producer can accept input.
            requestLayout()
            publishGeometry()
            #if AETHER_COUNTER_CLICKS
            if let window { clicks.presented(window, frame: number, time: when) }
            #endif
        }
    }

    private func publishGeometry() {
        guard last > 0, !ending, !closing, modal || (resizing == nil && requested == nil),
              let window, let view = window.contentView as? AndroidContent else { return }
        if let layer, layer.contentsGravity != .resizeAspect {
            positionFrame(layer, in: view.bounds, waiting: false)
        }
        view.displayedScale = frameScale
        view.presentedSize = CGSize(width: width, height: height)
        placePages()
        #if AETHER_DRAWABLE_EVIDENCE
        if CommandLine.arguments[3] == "Layout" {
            layoutProbe.advance(window, size: SIMD2(width, height), full: full)
        }
        #endif
    }

    func windowDidChangeBackingProperties(_ notification: Notification) {
        guard !ending, let window, let layer else { return }
        (window.contentView as? AndroidContent)?.cancel()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        layer.contentsScale = desktop ? frameScale : window.backingScaleFactor
        if width > 0 { layer.drawableSize = CGSize(width: width, height: height) }
        CATransaction.commit()
        print("window backing scale=\(window.backingScaleFactor)")
    }

    #if AETHER_DRAWABLE_EVIDENCE
    private var capturedPanel = false
    #endif

    func windowDidBecomeKey(_ notification: Notification) {
        // A field of a web page keeps the keyboard that it had.
        if let view = window?.contentView,
           (window?.firstResponder as? NSView)?.isDescendant(of: view) != true { window?.makeFirstResponder(view) }
        print("window focus acquired")
        #if !(AETHER_APP_SCRIPT || AETHER_COUNTER_CLICKS || AETHER_DRAWABLE_EVIDENCE)
        settingsLeft()
        #endif
        requestLayout()
        publishGeometry()
    }
    func windowDidResignKey(_ notification: Notification) {
        (window?.contentView as? AndroidContent)?.cancel()
        print("window focus lost")
    }
    private func restoreWindow() {
        guard !closing, !ending, !closeDeferred, let window,
              window.isVisible || window.isMiniaturized else { return }
        if window.isMiniaturized { window.deminiaturize(nil) }
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        restoreWindow()
        return false
    }

    #if AETHER_HOSTED_PRESENTATION
    private var dockSource: DispatchSourceRead?

    private func observeDock() {
        guard ProcessInfo.processInfo.environment["AETHER_DOCK_CONTROL"] == "1" else { return }
        let input = DispatchSource.makeReadSource(fileDescriptor: STDIN_FILENO, queue: .main)
        input.setEventHandler { [weak self] in
            MainActor.assumeIsolated {
                guard let self, !self.ending else { return }
                var bytes = [UInt8](repeating: 0, count: 64)
                let n = Darwin.read(STDIN_FILENO, &bytes, bytes.count)
                if n < 0 && (errno == EINTR || errno == EAGAIN) { return }
                if n > 0 && bytes.prefix(n).allSatisfy({ $0 == 1 }) {
                    self.restoreWindow()
                    return
                }
                self.dockSource?.cancel()
                // The hidden window already exists. The regular close path
                // defers withdrawal until the first real presentation.
                if let window = self.window { _ = self.windowShouldClose(window) }
            }
        }
        dockSource = input
        input.resume()
    }
    #endif

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        if let window { _ = windowShouldClose(window) }
        return .terminateCancel
    }

    func windowShouldClose(_ sender: NSWindow) -> Bool {
        // Stop accepting input, but keep presenting until WMS withdraws
        // the channel. Otherwise a blocked Canvas can never process finish.
        guard !closing, !ending else { return false }
        // AppKit exposes the window before Metal reports the first frame.
        // Until that receipt, Rust cannot authorize a close for this producer.
        // Keep the real timeout and EOF paths armed while a request is pending.
        guard last > 0 else {
            if !closeDeferred { print("close deferred until first receipt") }
            closeDeferred = true
            withdrawCovered()
            return false
        }
        #if AETHER_DRAWABLE_EVIDENCE
        evidence.save("close")
        #endif
        stopInput()
        var close = (Int64.min | (9 << 32)).littleEndian
        guard write(channel, &close, 8) == 8 else { finish(false); return false }
        print("close sent")
        withdrawCovered()
        return false
    }

    private func stopInput() {
        if let view = window?.contentView as? AndroidContent {
            view.cancel()
            view.deliver = nil
        }
        closing = true
        closeDeferred = false
        // ActivityRecord in r1 gives an app 500 ms to pause and 11 s to stop. One
        // that is still linking its programs needs more than a few of them.
        DispatchQueue.main.asyncAfter(deadline: .now() + 12) { [weak self] in self?.finish(false) }
    }

    func windowWillClose(_ notification: Notification) { finish(false) }

    private func finish(_ ok: Bool, line: Int = #line) {
        if ending { return }
        ending = true
        #if AETHER_HOSTED_PRESENTATION
        dockSource?.cancel()
        loading.end()
        #endif
        retryLink?.invalidate()
        retryLink = nil
        coolDown()
        source?.cancel()
        actionSource?.cancel()
        pagesSource?.cancel()
        if let pages, let stop = dlsym(pages, "aether_web_stop") {
            unsafeBitCast(stop, to: (@convention(c) () -> Void).self)()
        }
        if let view = window?.contentView as? AndroidContent {
            view.deliver = nil
            view.presentedSize = nil
            view.cancel()
        }
        window?.delegate = nil
        window?.orderOut(nil)
        layer?.removeFromSuperlayer()
        window?.close()
        window = nil
        layer = nil
        renderer = nil
        panel = nil
        overlays = [MTLBuffer?](repeating: nil, count: overlays.count)
        retained = nil
        retainedIos = nil
        iosTextures.removeAll()
        dummyBuffer = nil
        iosRenderer = nil
        layerRenderer = nil
        library = nil
        print("frames shared=\(iosFrames) mixed=\(mixedFrames) memory=\(memoryFrames) imported=\(iosImported) evicted=\(iosEvicted) refused=\(iosRefused)")
        if let source = iosSource {
            // Dispatch still watches the port until the handler runs.
            let port = iosRecv
            source.setCancelHandler {
                mach_port_deallocate(mach_task_self_, port)
                mach_port_mod_refs(mach_task_self_, port, MACH_PORT_RIGHT_RECEIVE, -1)
            }
            source.cancel()
            iosSource = nil
        }
        iosRecv = mach_port_t(MACH_PORT_NULL)
        queue = nil
        if displayed > 0 {
            print("displayed=\(displayed) mean_map_ms=\(mapTotal * 1000 / Double(displayed + (pending == nil ? 0 : 1))) mean_receipt_to_display_ms=\(presentTotal * 1000 / Double(displayed))")
        }
        // A locked session presents no drawable. Name it, so a revocation
        // under a locked screen is not read as a guest or runtime failure.
        if !ok, Self.screenLocked { print("screen_locked=1") }
        #if AETHER_COUNTER_CLICKS && !AETHER_APP_SCRIPT
        if ok && !clicks.completed { print("counter failure=incomplete") }
        #endif
        print(ok ? "revoked" : "presentation failed or revoked at \(line)")
        fflush(stdout)
        // EOF lets the supervisor stop this process. Record the cause first.
        close(channel)
        #if AETHER_COUNTER_CLICKS && !AETHER_APP_SCRIPT
        exit(ok && clicks.completed ? 0 : 1)
        #else
        exit(ok ? 0 : 1)
        #endif
    }
}
