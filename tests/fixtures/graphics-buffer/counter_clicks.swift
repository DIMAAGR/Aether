// Instrumented presenter only. Never capture the desktop or post global events.
import AppKit
import CryptoKit
import Metal
import QuartzCore
import Vision

// AET-069, Counter at 420 dpi. The text spans [0,1081][1080,1193] in the
// reference. Read only the projected band above the Increment button.
private func countBand(_ width: Int, _ height: Int) -> CGRect? {
    switch (width, height) {
    case (1080, 2400): return CGRect(x: 0, y: 1066, width: 1080, height: 129)
    case (1200, 2667): return CGRect(x: 0, y: 1184, width: 1200, height: 144)
    default: return nil
    }
}

private func readCount(_ image: CGImage) throws -> (Int, String) {
    for level: VNRequestTextRecognitionLevel in [.fast, .accurate] {
        let request = VNRecognizeTextRequest()
        request.recognitionLevel = level
        request.recognitionLanguages = ["en-US"]
        request.usesLanguageCorrection = false
        try VNImageRequestHandler(cgImage: image).perform([request])
        let text = (request.results ?? []).compactMap { $0.topCandidates(1).first?.string }
            .joined().filter { !$0.isWhitespace }
        // Vision reads the initial zero as O on the pinned Android control.
        if text == "Count:O" { return (0, text) }
        if text.hasPrefix("Count:"), let value = Int(text.dropFirst(6)), text == "Count:\(value)" {
            return (value, text)
        }
        print("counter unrecognized=\(text.debugDescription)")
    }
    throw CocoaError(.fileReadCorruptFile)
}

#if AETHER_COUNTER_CLICKS
@MainActor
final class CounterClicks {
    private var buffer: MTLBuffer?
    private var last: Data?
    private var expected = 0
    private var finished = false
    private(set) var completed = false
    private var region: CGRect?
    private var pitch = 0
    // AET-152: click count and a random gap range, validated by the Core.
    private let target: Int
    private let gap: ClosedRange<Int>
    private let delays: [Int]?

    init() {
        let environment = ProcessInfo.processInfo.environment
        target = environment["AETHER_TEST_COUNTER_TARGET"].flatMap(Int.init).map { min(max($0, 2), 200) } ?? 2
        let bounds = (environment["AETHER_TEST_COUNTER_GAP_MS"] ?? "0,0").split(separator: ",").compactMap { Int($0) }
        let range = bounds.count == 2 && bounds[0] <= bounds[1] ? bounds[0]...bounds[1] : 0...0
        gap = range
        if let schedule = environment["AETHER_TEST_COUNTER_DELAYS_MS"] {
            let parts = schedule.split(separator: ",", omittingEmptySubsequences: false)
            let parsed = parts.compactMap { Int($0) }
            guard parts.count == target, parsed.count == target,
                  parsed.allSatisfy({ range.contains($0) }),
                  environment["AETHER_TEST_COUNTER_SETTLE"] != "1" else { exit(2) }
            delays = parsed
            print("counter delays_ms=\(parsed.map(String.init).joined(separator: ","))")
        } else {
            delays = nil
        }
        print("clock \(Self.calibration()) target=\(target) gap_low_ms=\(gap.lowerBound) gap_high_ms=\(gap.upperBound)")
        fflush(stdout)
    }

    // Pair Mach uptime with the guest's CLOCK_MONOTONIC, the tightest of
    // several samples. The two clocks drift apart by tens of microseconds
    // in a session, so the analyzer interpolates the opening and closing pairs.
    private static func calibration() -> String {
        var best: (mach: UInt64, monotonic: UInt64, spread: UInt64)?
        for _ in 0..<8 {
            let before = CACurrentMediaTime()
            let monotonic = clock_gettime_nsec_np(CLOCK_MONOTONIC)
            let after = CACurrentMediaTime()
            let spread = UInt64((after - before) * 1e9)
            if best == nil || spread < best!.spread {
                best = (UInt64((before + after) / 2 * 1e9), monotonic, spread)
            }
        }
        return "mach_ns=\(best!.mach) monotonic_ns=\(best!.monotonic) spread_ns=\(best!.spread)"
    }

    // The presenter allows one pending drawable. Read the shared allocation
    // only after BOTH command completion and a positive presentation receipt.
    func encode(_ command: MTLCommandBuffer, _ target: MTLTexture) -> Bool {
        guard !finished else { return true }
        guard let band = countBand(target.width, target.height),
              region == nil || region == band, target.pixelFormat == .bgra8Unorm else { return false }
        if buffer == nil {
            region = band
            pitch = (target.width * 4 + 255) & ~255
            buffer = target.device.makeBuffer(length: pitch * Int(band.height), options: .storageModeShared)
        }
        guard let buffer, let copy = command.makeBlitCommandEncoder() else { return false }
        copy.copy(from: target, sourceSlice: 0, sourceLevel: 0,
                  sourceOrigin: MTLOrigin(x: 0, y: Int(band.minY), z: 0),
                  sourceSize: MTLSize(width: Int(band.width), height: Int(band.height), depth: 1),
                  to: buffer, destinationOffset: 0, destinationBytesPerRow: pitch, destinationBytesPerImage: buffer.length)
        copy.endEncoding()
        return true
    }

    func presented(_ window: NSWindow, frame: Int64, time: TimeInterval) {
        guard !finished, time > 0, let buffer, let band = region else { return }
        let begin = CACurrentMediaTime()
        let pixels = Data(bytes: buffer.contents(), count: buffer.length)
        guard pixels != last else { return }
        last = pixels
        let flags = CGBitmapInfo.byteOrder32Little.union(CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedFirst.rawValue))
        guard let provider = CGDataProvider(data: pixels as CFData),
              let space = CGColorSpace(name: CGColorSpace.sRGB),
              let image = CGImage(width: Int(band.width), height: Int(band.height), bitsPerComponent: 8,
                                  bitsPerPixel: 32, bytesPerRow: pitch, space: space, bitmapInfo: flags,
                                  provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent),
              let png = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])
        else { fail(window, "drawable"); return }
        let directory = URL(fileURLWithPath: CommandLine.arguments[5], isDirectory: true)
        do {
            let start = CACurrentMediaTime()
            let (value, text) = try readCount(image)
            let end = CACurrentMediaTime()
            guard value == expected else { fail(window, "unexpected_count_\(value)"); return }
            try png.write(to: directory.appendingPathComponent("count-\(value).png"), options: .withoutOverwriting)
            let hash = SHA256.hash(data: png).map { String(format: "%02x", $0) }.joined()
            print("counter value=\(value) frame=\(frame) begin_ns=\(UInt64(begin * 1e9)) ocr_ns=\(UInt64((end-start) * 1e9)) verified_ns=\(UInt64(CACurrentMediaTime() * 1e9)) sha256=\(hash) text=\(text)")
            fflush(stdout)
            if value == target {
                finished = true
                completed = true
                print("clock_end \(Self.calibration())")
                DispatchQueue.main.async { window.performClose(nil) }
            } else {
                expected += 1
                // Space gestures only in the explicit quiet-window control.
                if ProcessInfo.processInfo.environment["AETHER_TEST_COUNTER_SETTLE"] == "1" {
                    DispatchQueue.main.asyncAfter(deadline: .now() + 1) { self.click(window, id: value + 1) }
                } else if let delays {
                    let delay = Double(delays[value]) / 1000
                    DispatchQueue.main.asyncAfter(deadline: .now() + delay) { self.click(window, id: value + 1) }
                } else if gap.upperBound > 0 {
                    // Spread the click phase over the display and vsync periods.
                    let delay = Double(Int.random(in: gap)) / 1000
                    DispatchQueue.main.asyncAfter(deadline: .now() + delay) { self.click(window, id: value + 1) }
                } else {
                    DispatchQueue.main.async { self.click(window, id: value + 1) }
                }
            }
        } catch {
            try? png.write(to: directory.appendingPathComponent("failed-\(frame).png"), options: .withoutOverwriting)
            fail(window, "verification_\(error)")
        }
    }

    private func click(_ window: NSWindow, id: Int) {
        guard !finished, id == expected else { return }
        guard NSApp.isActive, window.isVisible, window.isKeyWindow, let view = window.contentView else {
            fail(window, "focus"); return
        }
        let point = view.convert(NSPoint(x: view.bounds.midX, y: view.bounds.height * 0.475), to: nil)
        for kind: NSEvent.EventType in [.leftMouseDown, .leftMouseUp] {
            guard window.isKeyWindow,
                  let event = NSEvent.mouseEvent(with: kind, location: point, modifierFlags: [],
                           timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                           context: nil, eventNumber: id, clickCount: 1, pressure: 1)
            else { fail(window, "event"); return }
            window.sendFixtureEvent(event)
        }
    }

    private func fail(_ window: NSWindow, _ reason: String) {
        finished = true
        print("counter failure=\(reason)")
        DispatchQueue.main.async { window.performClose(nil) }
    }
}
#else
// Offline check on preserved full drawables, cropped receipts or AET-069 images.
@main
private enum ReadCounter {
    static func main() throws {
        for path in CommandLine.arguments.dropFirst() {
            guard let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil),
                  let image = CGImageSourceCreateImageAtIndex(source, 0, nil) else { throw CocoaError(.fileReadCorruptFile) }
            let region: CGRect
            if let band = countBand(image.width, image.height) {
                region = band
            } else if (image.width, image.height) == (1200, 144) || (image.width, image.height) == (1080, 129) {
                region = CGRect(x: 0, y: 0, width: image.width, height: image.height)
            } else { throw CocoaError(.fileReadCorruptFile) }
            guard let strip = image.cropping(to: region) else { throw CocoaError(.fileReadCorruptFile) }
            let (value, text) = try readCount(strip)
            print("\(path) value=\(value) text=\(text)")
        }
    }
}
#endif
