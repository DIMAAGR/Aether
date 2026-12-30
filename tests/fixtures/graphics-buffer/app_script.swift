// Instrumented presenter only. Never capture the desktop or post global events.
// AET-149 build 42: a scripted functional battery for any admitted app. The
// script names drawable pixels, never host coordinates. Taps go through the
// presenter's own scripted events; checks read the presented drawable.
#if AETHER_APP_SCRIPT
import AppKit
import CryptoKit
import Metal
import Vision

private enum Step {
    case tap(Int, Int)
    case resize(Int, Int)
    case stretch(Int, Int)
    case key(String, UInt16)
    case type(String)
    case chord(String)
    case drag(CGPoint, CGPoint, Int)
    case touch(CGPoint?, down: Bool)
    case hold(Int)
    case wheel(CGPoint, Int)
    case expect(CGRect, String)
    case match(CGRect, String)
    case snapshot(String, panel: Bool)
    case wait(Int)
    case blur(Int)
    case front(Int)
    case minimize(Int)
    case fullscreen(Bool)
    case more
    case close
}

// Per step, counted once Vision is ready. A wait step may last up to 10 s.
private let deadline = 20.0
// The author of the next part looks at a picture first.
private let patience = 120.0

private func number(_ text: String, below limit: Int) -> Int? {
    guard !text.isEmpty, text.count <= 4, text.allSatisfy(\.isASCII), text.allSatisfy(\.isNumber),
          text == "0" || !text.hasPrefix("0"), let value = Int(text), value < limit else { return nil }
    return value
}

/// One step per line: `tap X Y`, `expect X Y W H TEXT[,TEXT...]` (the region's
/// reading, whitespace removed, contains one of the comma-separated texts),
/// `match X Y W H SHA256` (the region's sRGB RGBA8 pixels, without OCR),
/// `key a|tab|enter|delete` (local down/up pair), `type TEXT` (one pair per
/// character), `chord a|c|v|x` (Command shortcut), `snapshot NAME`,
/// `drag X1 Y1 X2 Y2 MS` (press, hold for MS, move in steps, release; equal
/// points are a long press), `press X Y`, `move X Y` and `release` (the same
/// gesture in parts, so that other steps can look at it), `hold N` (delete held for N repeats),
/// `wheel X Y [-]POINTS` (trackpad distance in ten steps, negative scrolls on),
/// `panel NAME` (a new, visibly changed modal presentation),
/// `resize W H` (drawable pixels inside the session display),
/// `stretch W H` (the same change of the window, without waiting for the app),
/// `wait MS` (up to 10000), `close`,
/// `blur MS` (hide the Mac app, bring it back and take the keyboard again),
/// `minimize MS` (send the window to the Dock and bring it back),
/// `fullscreen on|off` (the native full screen of the Mac; prints the geometry it reached),
/// `front MS` (after MS, take the keyboard back from another window, which stays open).
/// `more` (only as the last step: go on with the file named after this script plus `.1`, `.2`...,
/// which a player writes after looking at a snapshot; it has 120 s, and a missing file fails the script).
/// Lines starting with `#` are comments. The last step closes or asks for more.
private func parse(_ text: String, width: Int, height: Int) -> [Step]? {
    var steps: [Step] = []
    let desktop = PresentationArea.desktopExtent != nil
    let limit = PresentationArea.desktopExtent ?? SIMD2(width, height)
    let scale = Int(PresentationArea.desktopScale)
    var viewportWidth = width, viewportHeight = height
    for line in text.split(separator: "\n", omittingEmptySubsequences: false) {
        if line.isEmpty || line.hasPrefix("#") { continue }
        let f = line.split(separator: " ", omittingEmptySubsequences: false).map(String.init)
        if f[0] == "type" {
            let text = String(line.dropFirst(5))
            guard (1...64).contains(text.count), text.allSatisfy({ !$0.isNewline }) else { return nil }
            steps.append(.type(text))
            continue
        }
        switch (f[0], f.count) {
        case ("chord", 2):
            guard ["a", "c", "v", "x"].contains(f[1]) else { return nil }
            steps.append(.chord(f[1]))
        case ("hold", 2):
            guard let count = number(f[1], below: 101), count > 0 else { return nil }
            steps.append(.hold(count))
        case ("wheel", 4):
            guard let x = number(f[1], below: viewportWidth), let y = number(f[2], below: viewportHeight),
                  let points = number(f[3].hasPrefix("-") ? String(f[3].dropFirst()) : f[3], below: 5000) else { return nil }
            steps.append(.wheel(CGPoint(x: x, y: y), f[3].hasPrefix("-") ? -points : points))
        case ("press", 3), ("move", 3):
            guard let x = number(f[1], below: viewportWidth), let y = number(f[2], below: viewportHeight) else { return nil }
            steps.append(.touch(CGPoint(x: x, y: y), down: f[0] == "press"))
        case ("release", 1):
            steps.append(.touch(nil, down: false))
        case ("drag", 6):
            guard let x = number(f[1], below: viewportWidth), let y = number(f[2], below: viewportHeight),
                  let u = number(f[3], below: viewportWidth), let v = number(f[4], below: viewportHeight),
                  let ms = number(f[5], below: 3001) else { return nil }
            steps.append(.drag(CGPoint(x: x, y: y), CGPoint(x: u, y: v), ms))
        case ("key", 2):
            switch f[1] {
            case "a": steps.append(.key("a", 0))
            case "tab": steps.append(.key("\t", 48))
            case "enter": steps.append(.key("\r", 36))
            case "delete": steps.append(.key("\u{7f}", 51))
            case "back": steps.append(.key("\u{1b}", 53))
            default: return nil
            }
        case ("tap", 3):
            guard let x = number(f[1], below: viewportWidth), let y = number(f[2], below: viewportHeight) else { return nil }
            steps.append(.tap(x, y))
        case ("resize", 3), ("stretch", 3):
            guard let w = number(f[1], below: limit.x + 1), let h = number(f[2], below: limit.y + 1),
                  desktop ? (w >= max(240,220*scale) && h >= max(240,180*scale) && w % scale == 0 && h % scale == 0)
                          : (w >= 240 && h >= 240 && (w == width || h == height)
                             && (w == width || w % 10 == 0) && (h == height || h % 10 == 0)),
                  w != viewportWidth || h != viewportHeight else { return nil }
            if f[0] == "stretch" { steps.append(.stretch(w, h)); break }
            steps.append(.resize(w, h))
            viewportWidth = w
            viewportHeight = h
        case ("expect", 6):
            guard let x = number(f[1], below: viewportWidth), let y = number(f[2], below: viewportHeight),
                  let w = number(f[3], below: viewportWidth + 1), let h = number(f[4], below: viewportHeight + 1),
                  w > 0, h > 0, x + w <= viewportWidth, y + h <= viewportHeight,
                  (1...64).contains(f[5].count),
                  f[5].unicodeScalars.allSatisfy({ (0x21...0x7e).contains($0.value) }) else { return nil }
            steps.append(.expect(CGRect(x: x, y: y, width: w, height: h), f[5]))
        case ("match", 6):
            guard let x = number(f[1], below: viewportWidth), let y = number(f[2], below: viewportHeight),
                  let w = number(f[3], below: viewportWidth + 1), let h = number(f[4], below: viewportHeight + 1),
                  w > 0, h > 0, x + w <= viewportWidth, y + h <= viewportHeight, f[5].count == 64,
                  f[5].unicodeScalars.allSatisfy({ ("0"..."9").contains(Character($0)) || ("a"..."f").contains(Character($0)) })
            else { return nil }
            steps.append(.match(CGRect(x: x, y: y, width: w, height: h), f[5]))
        case ("snapshot", 2), ("panel", 2):
            guard (1...32).contains(f[1].count),
                  f[1].unicodeScalars.allSatisfy({ CharacterSet.lowercaseLetters.contains($0) && $0.isASCII
                      || ("0"..."9").contains(Character($0)) || $0 == "-" }) else { return nil }
            steps.append(.snapshot(f[1], panel: f[0] == "panel"))
        case ("front", 2):
            guard let ms = number(f[1], below: 10001), ms > 0 else { return nil }
            steps.append(.front(ms))
        case ("minimize", 2):
            guard let ms = number(f[1], below: 10001), ms > 0 else { return nil }
            steps.append(.minimize(ms))
        case ("fullscreen", 2):
            guard ["on", "off"].contains(f[1]) else { return nil }
            steps.append(.fullscreen(f[1] == "on"))
        case ("wait", 2), ("blur", 2):
            guard let ms = number(f[1], below: 10001), ms > 0 else { return nil }
            steps.append(f[0] == "wait" ? .wait(ms) : .blur(ms))
        case ("close", 1):
            steps.append(.close)
        case ("more", 1):
            steps.append(.more)
        default:
            return nil
        }
    }
    guard (1...256).contains(steps.count) else { return nil }
    if steps.dropLast().contains(where: { if case .more = $0 { return true }; return false }) { return nil }
    switch steps.last! {
    case .close, .more: return steps
    default: return nil
    }
}

// Each recognition level reads on its own. On this host the accurate
// model can fail (e5rt error 13) while fast still reads; fail only if both do.
// Rendering is deterministic for a given font and scale, so a reference
// digest checks content the OCR cannot read (short numbers on this host).
private func digest(_ image: CGImage) -> String? {
    let (w, h) = (image.width, image.height)
    var pixels = [UInt8](repeating: 0, count: w * h * 4)
    guard let space = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
    let drawn: Bool = pixels.withUnsafeMutableBytes { raw in
        guard let context = CGContext(data: raw.baseAddress, width: w, height: h, bitsPerComponent: 8,
                                      bytesPerRow: w * 4, space: space,
                                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return false }
        context.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
        return true
    }
    guard drawn else { return nil }
    return SHA256.hash(data: pixels).map { String(format: "%02x", $0) }.joined()
}

private func read(_ image: CGImage) throws -> String {
    var seen: [String] = []
    var failure: Error?
    for level: VNRequestTextRecognitionLevel in [.fast, .accurate] {
        let request = VNRecognizeTextRequest()
        request.recognitionLevel = level
        request.recognitionLanguages = ["en-US"]
        request.usesLanguageCorrection = false
        do {
            try VNImageRequestHandler(cgImage: image).perform([request])
        } catch {
            failure = error
            continue
        }
        seen.append((request.results ?? []).compactMap { $0.topCandidates(1).first?.string }
            .joined().filter { !$0.isWhitespace })
    }
    if seen.isEmpty, let failure { throw failure }
    return seen.joined(separator: "|")
}

@MainActor
final class AppScript {
    private var steps: [Step] = []
    private var index = 0
    private var part = 0
    private var started = 0.0
    private var finished = false
    private var buffer: MTLBuffer?
    private var size = (width: 0, height: 0, pitch: 0)
    private var last: Data?
    private var latest: (CGImage, Int64)?
    private var unread = false
    private var presentedPanel = false
    private var beforePanel: Data?
    private var touching: NSPoint?
    private var reading = false
    private var resizePending = false
    private var scale: CGFloat?
    private var ocrReady = false
    private lazy var ocr = DispatchQueue(label: "aether.app-script.ocr", qos: .userInitiated)
    private let directory = URL(fileURLWithPath: CommandLine.arguments[6], isDirectory: true)

    // The presenter allows one pending drawable. Read the shared copy only
    // after both command completion and a positive presentation receipt.
    func encode(_ command: MTLCommandBuffer, _ target: MTLTexture) -> Bool {
        guard !finished else { return true }
        guard target.pixelFormat == .bgra8Unorm, target.width > 0, target.height > 0 else { return false }
        if steps.isEmpty {
            guard let text = try? String(contentsOfFile: CommandLine.arguments[5], encoding: .utf8),
                  let parsed = parse(text, width: target.width, height: target.height) else {
                finished = true
                print("script failure=malformed")
                fflush(stdout)
                return false
            }
            steps = parsed
            started = CACurrentMediaTime()
            print("script steps=\(steps.count) drawable=\(target.width)x\(target.height)")
            if parsed.contains(where: { if case .expect = $0 { return true }; return false }) {
                prepareOCR()
            } else {
                // No text recognition. Start the first deadline on presentation.
                ocrReady = true
            }
        }
        let pitch = (target.width * 4 + 255) / 256 * 256
        if size != (target.width, target.height, pitch) {
            size = (target.width, target.height, pitch)
            buffer = target.device.makeBuffer(length: pitch * target.height, options: .storageModeShared)
        }
        guard let buffer, let copy = command.makeBlitCommandEncoder() else { return false }
        copy.copy(from: target, sourceSlice: 0, sourceLevel: 0, sourceOrigin: MTLOrigin(x: 0, y: 0, z: 0),
                  sourceSize: MTLSize(width: target.width, height: target.height, depth: 1),
                  to: buffer, destinationOffset: 0, destinationBytesPerRow: pitch,
                  destinationBytesPerImage: pitch * target.height)
        copy.endEncoding()
        return true
    }

    func presented(_ window: NSWindow, frame: Int64, time: TimeInterval, panel: Bool = false) {
        guard !finished, time > 0, let buffer else { return }
        let pixels = Data(bytes: buffer.contents(), count: buffer.length)
        // A base redraw may already include the final panel pixels. Check
        // the panel receipt against the drawable that received the tap.
        presentedPanel = panel && beforePanel.map { $0 != pixels } == true
        guard pixels != last || presentedPanel else { return }
        last = pixels
        let flags = CGBitmapInfo.byteOrder32Little.union(CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedFirst.rawValue))
        guard let provider = CGDataProvider(data: pixels as CFData),
              let space = CGColorSpace(name: CGColorSpace.sRGB),
              let image = CGImage(width: size.width, height: size.height, bitsPerComponent: 8, bitsPerPixel: 32,
                                  bytesPerRow: size.pitch, space: space, bitmapInfo: flags, provider: provider,
                                  decode: nil, shouldInterpolate: false, intent: .defaultIntent)
        else { fail(window, "drawable"); return }
        // A check reads only a frame that differs from the one it last read.
        if ocrReady && latest == nil { arm() }
        latest = (image, frame)
        unread = true
        if !reading { run(window) }
    }

    private weak var window: NSWindow?

    private func prepareOCR() {
        // Vision loads its models on first use; do it before the first check.
        ocr.async {
            let begin = CACurrentMediaTime()
            if let context = CGContext(data: nil, width: 64, height: 32, bitsPerComponent: 8, bytesPerRow: 0,
                                       space: CGColorSpaceCreateDeviceGray(), bitmapInfo: 0),
               let blank = context.makeImage() {
                _ = try? read(blank)
            }
            print("script ocr_ready_ms=\(Int((CACurrentMediaTime() - begin) * 1000))")
            DispatchQueue.main.async { MainActor.assumeIsolated { self.ready() } }
        }
    }

    // Steps start once Vision is ready, so its first load is not counted.
    private func ready() {
        ocrReady = true
        if let window {
            arm()
            run(window)
        }
    }

    /// Points of one drawable pixel before the first resize. Every step uses
    /// it, so a smaller window can return to the size it had.
    private func originalScale(_ view: NSView) -> CGFloat {
        if PresentationArea.desktopExtent != nil { return 1 / PresentationArea.desktopScale }
        if let scale { return scale }
        let first = min(view.bounds.width / CGFloat(size.width), view.bounds.height / CGFloat(size.height))
        scale = first
        return first
    }

    private func arm() {
        let current = index, reads = reading
        DispatchQueue.main.asyncAfter(deadline: .now() + (reading ? patience : deadline)) { [weak self] in
            guard let self, let window = self.window, !self.finished, self.index == current, self.reading == reads else { return }
            self.fail(window, "timeout step=\(current + 1)")
        }
    }

    private func run(_ window: NSWindow) {
        self.window = window
        while ocrReady, !finished, !reading, index < steps.count, let (image, frame) = latest {
            let step = index + 1
            switch steps[index] {
            case .wheel(let at, let points):
                guard let location = point(window, at) else { fail(window, "focus step=\(step)"); return }
                reading = true
                for n in 1...10 {
                    DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(n * 16)) { [weak self, weak window] in
                        guard let self, let window, !self.finished else { return }
                        self.sent("wheel")
                        window.sendFixtureScroll(location, CGFloat(points) / 10)
                        guard n == 10 else { return }
                        self.reading = false
                        print("script step=\(step) wheel frame=\(frame) at_ms=\(self.ms())")
                        self.advance(window)
                        self.run(window)
                    }
                }
                return
            case .hold(let count):
                guard press(window, "\u{7f}", 51, repeats: count) else { fail(window, "key focus step=\(step)"); return }
                print("script step=\(step) hold=\(count) frame=\(frame) at_ms=\(ms())")
                unread = false
                advance(window)
                if index < steps.count, case .wait = steps[index] { continue }
                return
            case .key(let text, let code):
                guard press(window, text, code, [.keyDown]) else { fail(window, "key focus step=\(step)"); return }
                print("script step=\(step) keys frame=\(frame) at_ms=\(ms())")
                // A person takes about this long to let go of a key, and what
                // the press opens may take the release.
                reading = true
                DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(80)) { [weak self, weak window] in
                    guard let self, let window, !self.finished else { return }
                    self.reading = false
                    guard self.press(window, text, code, [.keyUp]) else {
                        self.fail(window, "key focus step=\(step)")
                        return
                    }
                    self.advance(window)
                    self.run(window)
                }
                return
            case .type, .chord:
                let sent: Bool
                switch steps[index] {
                case .type(let text): sent = text.allSatisfy { press(window, String($0), 0) }
                case .chord(let text): sent = press(window, text, 0, chord: true)
                default: sent = false
                }
                guard sent else { fail(window, "key focus step=\(step)"); return }
                print("script step=\(step) keys frame=\(frame) at_ms=\(ms())")
                unread = false
                advance(window)
                if index < steps.count, case .wait = steps[index] { continue }
                return
            case .touch(let to, let down):
                guard down == (touching == nil) else { fail(window, "touch step=\(step)"); return }
                guard let to, let from = touching else {
                    let at = to.flatMap { point(window, $0) } ?? touching
                    guard let at, mouse(window, down ? .leftMouseDown : .leftMouseUp, at, id: step) else {
                        fail(window, "focus step=\(step)")
                        return
                    }
                    touching = down ? at : nil
                    print("script step=\(step) \(down ? "press" : "release") frame=\(frame) at_ms=\(ms())")
                    advance(window)
                    continue
                }
                guard let end = point(window, to) else { fail(window, "focus step=\(step)"); return }
                reading = true
                for n in 1...12 {
                    DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(n * 16)) { [weak self, weak window] in
                        guard let self, let window, !self.finished else { return }
                        let part = CGFloat(n) / 12
                        let at = NSPoint(x: from.x + (end.x - from.x) * part, y: from.y + (end.y - from.y) * part)
                        guard self.mouse(window, .leftMouseDragged, at, id: step) else {
                            self.fail(window, "focus step=\(step)")
                            return
                        }
                        guard n == 12 else { return }
                        self.touching = end
                        self.reading = false
                        print("script step=\(step) move frame=\(frame) at_ms=\(self.ms())")
                        self.advance(window)
                        self.run(window)
                    }
                }
                return
            case .drag(let from, let to, let hold):
                guard let begin = point(window, from), let end = point(window, to),
                      mouse(window, .leftMouseDown, begin, id: step) else { fail(window, "focus step=\(step)"); return }
                reading = true
                let moves = from == to ? 0 : 12
                for n in 0...moves {
                    DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(hold + n * 16)) { [weak self, weak window] in
                        guard let self, let window, !self.finished else { return }
                        let part = moves == 0 ? 1 : CGFloat(n) / CGFloat(moves)
                        let at = NSPoint(x: begin.x + (end.x - begin.x) * part, y: begin.y + (end.y - begin.y) * part)
                        guard moves == 0 || self.mouse(window, .leftMouseDragged, at, id: step),
                              n < moves || self.mouse(window, .leftMouseUp, at, id: step)
                        else { self.fail(window, "focus step=\(step)"); return }
                        guard n == moves else { return }
                        self.reading = false
                        print("script step=\(step) drag frame=\(frame) at_ms=\(self.ms())")
                        self.advance(window)
                        self.run(window)
                    }
                }
                return
            case .tap(let x, let y):
                if steps[index...].contains(where: { if case .snapshot(_, true) = $0 { return true }; return false }) {
                    beforePanel = last
                }
                guard tap(window, x, y, id: step) else { fail(window, "focus step=\(step)"); return }
                print("script step=\(step) tap x=\(x) y=\(y) frame=\(frame) at_ms=\(ms())")
                // Later taps and checks wait for a frame drawn after this
                // tap; a wait step does not.
                unread = false
                advance(window)
                if index < steps.count, case .wait = steps[index] { continue }
                return
            case .stretch(let w, let h):
                guard let view = window.contentView else { fail(window, "stretch step=\(step)"); return }
                let scale = originalScale(view)
                sent("stretch")
                window.setContentSize(CGSize(width: CGFloat(w) * scale, height: CGFloat(h) * scale))
                print("script step=\(step) stretch=\(w)x\(h) frame=\(frame) at_ms=\(ms())")
                advance(window)
            case .resize(let w, let h):
                if resizePending {
                    guard unread, frame < 1 << 62, image.width == w, image.height == h else { return }
                    resizePending = false
                    print("script step=\(step) resize=\(w)x\(h) frame=\(frame) at_ms=\(ms())")
                    advance(window)
                } else {
                    guard aside || NSApp.isActive && window.isKeyWindow, window.isVisible, let view = window.contentView,
                          image.width != w || image.height != h else { fail(window, "resize step=\(step)"); return }
                    let scale = originalScale(view)
                    guard scale.isFinite, scale > 0 else { fail(window, "resize bounds step=\(step)"); return }
                    resizePending = true
                    unread = false
                    // AppKit invokes the production resize delegate. Wait for
                    // its actual drawable receipt before permitting input.
                    window.setContentSize(CGSize(width: CGFloat(w) * scale, height: CGFloat(h) * scale))
                    return
                }
            case .snapshot(let name, let panel):
                guard !panel || (unread && presentedPanel) else { return }
                reading = true
                withPages(image) { [weak self, weak window] image in
                    guard let self, let window, !self.finished else { return }
                    self.reading = false
                    guard let hash = self.save(image, "\(step)-\(name)") else { self.fail(window, "snapshot step=\(step)"); return }
                    if panel { print("script panel frame=\(frame)") }
                    print("script step=\(step) snapshot=\(name) frame=\(frame) sha256=\(hash) at_ms=\(self.ms())")
                    if panel { self.unread = false; self.beforePanel = nil }
                    self.advance(window)
                    self.run(window)
                }
                return
            case .match(let region, let reference):
                guard unread else { return }
                unread = false
                guard let crop = image.cropping(to: region), let seen = digest(crop) else {
                    fail(window, "region step=\(step)"); return
                }
                guard seen == reference else {
                    print("script step=\(step) waiting digest=\(seen) frame=\(frame) at_ms=\(ms())")
                    return
                }
                guard let hash = save(crop, "\(step)-match") else { fail(window, "save step=\(step)"); return }
                print("script step=\(step) match=\(reference.prefix(16)) frame=\(frame) sha256=\(hash) at_ms=\(ms())")
                advance(window)
            case .expect(let region, let text):
                guard unread else { return }
                unread = false
                guard image.cropping(to: region) != nil else { fail(window, "region step=\(step)"); return }
                // Vision runs off the main thread, so presentation and the
                // hold deadline keep running while it reads.
                reading = true
                withPages(image) { [weak self, weak window] image in
                guard let self, let crop = image.cropping(to: region) else { return }
                self.ocr.async { [weak self, weak window] in
                    let seen: String
                    do { seen = try read(crop) } catch { seen = "error:\(error)" }
                    DispatchQueue.main.async {
                        MainActor.assumeIsolated {
                            guard let self, let window else { return }
                            self.reading = false
                            self.checked(window, crop, seen, step: step, text: text, frame: frame)
                        }
                    }
                }
                }
                return
            case .wait(let ms):
                reading = true
                DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(ms)) { [weak self, weak window] in
                    guard let self, let window, !self.finished else { return }
                    self.reading = false
                    print("script step=\(step) wait=\(ms) at_ms=\(self.ms())")
                    self.advance(window)
                    self.run(window)
                }
                return
            case .blur(let ms):
                guard NSApp.isActive, window.isKeyWindow else { fail(window, "blur step=\(step)"); return }
                reading = true
                NSApp.hide(nil)
                DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(ms)) { [weak self, weak window] in
                    guard let self, let window, !self.finished else { return }
                    let lost = !window.isKeyWindow
                    NSApp.unhide(nil)
                    NSApp.activate(ignoringOtherApps: true)
                    window.makeKeyAndOrderFront(nil)
                    // Activation takes a turn of the run loop. The next step
                    // checks the focus again.
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.7) { [weak self, weak window] in
                        guard let self, let window, !self.finished else { return }
                        self.reading = false
                        guard lost, window.isKeyWindow else { self.fail(window, "blur step=\(step) lost=\(lost)"); return }
                        print("script step=\(step) blur=\(ms) at_ms=\(self.ms())")
                        self.advance(window)
                        self.run(window)
                    }
                }
                return
            case .minimize(let ms):
                guard window.isKeyWindow, !window.isMiniaturized else { fail(window, "minimize step=\(step)"); return }
                reading = true
                window.miniaturize(nil)
                DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(ms)) { [weak self, weak window] in
                    guard let self, let window, !self.finished else { return }
                    let docked = window.isMiniaturized
                    window.deminiaturize(nil)
                    NSApp.activate(ignoringOtherApps: true)
                    window.makeKeyAndOrderFront(nil)
                    // The Dock animation ends before the next step.
                    DispatchQueue.main.asyncAfter(deadline: .now() + 1.2) { [weak self, weak window] in
                        guard let self, let window, !self.finished else { return }
                        self.reading = false
                        guard docked, !window.isMiniaturized, window.isKeyWindow else {
                            self.fail(window, "minimize step=\(step) docked=\(docked)"); return
                        }
                        print("script step=\(step) minimize=\(ms) at_ms=\(self.ms())")
                        self.advance(window)
                        self.run(window)
                    }
                }
                return
            case .fullscreen(let on):
                guard window.isKeyWindow, window.styleMask.contains(.fullScreen) != on else {
                    fail(window, "fullscreen step=\(step)"); return
                }
                reading = true
                window.toggleFullScreen(nil)
                // The space animation and the drawable of the new size.
                DispatchQueue.main.asyncAfter(deadline: .now() + 3) { [weak self, weak window] in
                    guard let self, let window, !self.finished else { return }
                    self.reading = false
                    guard window.styleMask.contains(.fullScreen) == on, window.isKeyWindow,
                          let view = window.contentView else {
                        self.fail(window, "fullscreen step=\(step) reached=\(!on)"); return
                    }
                    let points = view.bounds.size
                    print("script step=\(step) fullscreen=\(on) points=\(Int(points.width))x\(Int(points.height)) " +
                          "backing=\(window.backingScaleFactor) drawable=\(self.size.width)x\(self.size.height) at_ms=\(self.ms())")
                    self.advance(window)
                    self.run(window)
                }
                return
            case .front(let ms):
                reading = true
                DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(ms)) { [weak self, weak window] in
                    guard let self, let window, !self.finished else { return }
                    let lost = !window.isKeyWindow
                    NSApp.activate(ignoringOtherApps: true)
                    window.makeKeyAndOrderFront(nil)
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.7) { [weak self, weak window] in
                        guard let self, let window, !self.finished else { return }
                        self.reading = false
                        guard lost, window.isKeyWindow else { self.fail(window, "front step=\(step) lost=\(lost)"); return }
                        print("script step=\(step) front=\(ms) at_ms=\(self.ms())")
                        self.advance(window)
                        self.run(window)
                    }
                }
                return
            case .more:
                reading = true
                arm()
                follow(window, step: step)
                return
            case .close:
                finished = true
                print("script complete steps=\(steps.count) at_ms=\(ms())")
                fflush(stdout)
                DispatchQueue.main.async { window.performClose(nil) }
                return
            }
        }
    }

    /// The next part of the script, once its author has written it.
    private func follow(_ window: NSWindow, step: Int) {
        guard !finished else { return }
        guard let text = try? String(contentsOfFile: "\(CommandLine.arguments[5]).\(part + 1)", encoding: .utf8) else {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { [weak self, weak window] in
                guard let self, let window else { return }
                self.follow(window, step: step)
            }
            return
        }
        part += 1
        reading = false
        guard let next = parse(text, width: size.width, height: size.height) else { fail(window, "malformed part=\(part)"); return }
        steps += next
        print("script step=\(step) part=\(part) steps=\(next.count) at_ms=\(ms())")
        advance(window)
        run(window)
    }

    private func checked(_ window: NSWindow, _ crop: CGImage, _ seen: String, step: Int, text: String, frame: Int64) {
        guard !finished, index + 1 == step else { return }
        let accepted = text.split(separator: ",")
        if seen.split(separator: "|").contains(where: { reading in accepted.contains { reading.contains($0) } }) {
            guard let hash = save(crop, "\(step)-expect") else { fail(window, "save step=\(step)"); return }
            print("script step=\(step) expect=\(text) frame=\(frame) sha256=\(hash) at_ms=\(ms())")
            advance(window)
        } else {
            print("script step=\(step) waiting seen=\(seen.debugDescription) frame=\(frame) at_ms=\(ms())")
            // Vision may miss text on a frame it reads correctly later. An
            // idle app draws no new frame, so read the latest one again.
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { [weak self, weak window] in
                guard let self, let window, !self.finished, !self.reading, self.index + 1 == step else { return }
                self.unread = true
                self.run(window)
            }
        }
        run(window)
    }

    private func ms() -> Int { Int((CACurrentMediaTime() - started) * 1000) }

    private func advance(_ window: NSWindow) {
        index += 1
        fflush(stdout)
        arm()
    }

    /// The moment one event is handed to AppKit, on the clock of `presented=`.
    private func sent(_ kind: String) { print("input=\(kind) time=\(CACurrentMediaTime())") }

    private func press(_ window: NSWindow, _ text: String, _ code: UInt16, _ parts: [NSEvent.EventType] = [.keyDown, .keyUp], chord: Bool = false, repeats: Int = 0) -> Bool {
        let flags: NSEvent.ModifierFlags = chord ? .command : text != text.lowercased() ? .shift : []
        let kinds = Array(repeating: NSEvent.EventType.keyDown, count: repeats) + (chord ? [.keyDown] : parts)
        for (index, kind) in kinds.enumerated() {
            guard aside || NSApp.isActive && window.isKeyWindow, window.isVisible,
                  let view = window.contentView,
                  // Also a field of a web page.
                  (window.firstResponder as? NSView)?.isDescendant(of: view) == true,
                  let event = NSEvent.keyEvent(with: kind, location: .zero, modifierFlags: flags,
                      timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                      context: nil, characters: text, charactersIgnoringModifiers: text,
                      isARepeat: index > 0 && kind == .keyDown, keyCode: code)
            else { return false }
            if kind == .keyDown { sent("key") }
            window.sendFixtureEvent(event, shortcut: chord)
        }
        return true
    }

    /// A drawable pixel in window coordinates.
    private func point(_ window: NSWindow, _ pixel: CGPoint) -> NSPoint? {
        guard let view = window.contentView else { return nil }
        let pixels = CGSize(width: size.width, height: size.height)
        let desktop = PresentationArea.desktopExtent != nil
        let bounds = desktop ? PresentationArea.desktopRect(view.bounds, pixels) : view.bounds
        guard let area = PresentationArea(bounds: bounds, size: pixels) else { return nil }
        return view.convert(NSPoint(x: area.rect.minX + (pixel.x + 0.5) / CGFloat(size.width) * area.rect.width,
                                    y: area.rect.maxY - (pixel.y + 0.5) / CGFloat(size.height) * area.rect.height), to: nil)
    }

    private func mouse(_ window: NSWindow, _ kind: NSEvent.EventType, _ at: NSPoint, id: Int) -> Bool {
        guard aside || NSApp.isActive && window.isKeyWindow, window.isVisible,
              let event = NSEvent.mouseEvent(with: kind, location: at, modifierFlags: [],
                       timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                       context: nil, eventNumber: id, clickCount: 1, pressure: 1)
        else { return false }
        sent(kind == .leftMouseDown ? "down" : kind == .leftMouseUp ? "up" : "drag")
        window.sendFixtureEvent(event)
        return true
    }

    private func tap(_ window: NSWindow, _ x: Int, _ y: Int, id: Int) -> Bool {
        guard let at = point(window, CGPoint(x: x, y: y)) else { return false }
        return mouse(window, .leftMouseDown, at, id: id) && mouse(window, .leftMouseUp, at, id: id)
    }

    /// The picture of the app is clear where a page of WebKit is behind it.
    private func withPages(_ image: CGImage, _ done: @escaping (CGImage) -> Void) {
        guard let path = ProcessInfo.processInfo.environment["AETHER_WINDOW_PAGES_LIBRARY"],
              let library = dlopen(path, RTLD_NOW | RTLD_NOLOAD), let made = dlsym(library, "aether_web_picture")
        else { return done(image) }
        typealias Picture = @convention(c) (UnsafeRawPointer, @escaping @convention(block) (UnsafeRawPointer?) -> Void) -> Void
        unsafeBitCast(made, to: Picture.self)(Unmanaged.passUnretained(image).toOpaque()) { all in
            done(all.map { Unmanaged<CGImage>.fromOpaque($0).takeUnretainedValue() } ?? image)
        }
    }

    private func save(_ image: CGImage, _ name: String) -> String? {
        guard let png = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:]),
              (try? png.write(to: directory.appendingPathComponent("\(name).png"), options: .withoutOverwriting)) != nil
        else { return nil }
        return SHA256.hash(data: png).map { String(format: "%02x", $0) }.joined()
    }

    private func fail(_ window: NSWindow, _ reason: String) {
        finished = true
        if let last, let provider = CGDataProvider(data: last as CFData),
           let space = CGColorSpace(name: CGColorSpace.sRGB),
           let image = CGImage(width: size.width, height: size.height, bitsPerComponent: 8, bitsPerPixel: 32,
                               bytesPerRow: size.pitch, space: space,
                               bitmapInfo: CGBitmapInfo.byteOrder32Little.union(CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedFirst.rawValue)),
                               provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent) {
            _ = save(image, "failed")
        }
        print("script failure=\(reason)")
        fflush(stdout)
        DispatchQueue.main.async { window.performClose(nil) }
    }
}

typealias CounterClicks = AppScript
#endif
