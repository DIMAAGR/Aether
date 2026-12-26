// AET-214: how long macOS takes from the submission of a frame to the screen,
// by the way it is presented. A tap comes after a rest, and the frame that
// answers it 20 ms later. Then 90 frames come one per refresh.
// Opens one window that never takes the focus.
// A round that something covered is thrown away and repeated.
// `off_refresh` is how far the reported times are from the refreshes of the
// screen. Times between two refreshes say nothing about when it was seen.
// usage: present_latency ROUNDS [variant,...] [REST_MS]  (one line of JSON per variant and round)
import AppKit
import Metal
import QuartzCore

struct Variant { var name = "", render = false, sync = false, drawables = 3, warm = false, link = false }
let all = [
    Variant(name: "base"),                                        // the window of Aether without its warm-up
    Variant(name: "warm", warm: true),                            // the same with it, as delivered
    Variant(name: "render", render: true),                        // framebufferOnly
    Variant(name: "render-warm", render: true, warm: true),
    Variant(name: "sync", sync: true),
    Variant(name: "two", drawables: 2),
    Variant(name: "two-sync", sync: true, drawables: 2),
    Variant(name: "two-warm", drawables: 2, warm: true),
    Variant(name: "link", render: true, link: true),              // CAMetalDisplayLink, latency 1
]
let kernel = """
#include <metal_stdlib>
using namespace metal;
kernel void fill(texture2d<float, access::write> to [[texture(0)]], constant float &v [[buffer(0)]], uint2 at [[thread_position_in_grid]]) {
    to.write(float4(v, 0.2, 0.4, 1), at); }
"""

final class Bench: NSObject, NSApplicationDelegate, CAMetalDisplayLinkDelegate {
    let device = MTLCreateSystemDefaultDevice()!
    lazy var queue = device.makeCommandQueue()!
    lazy var pipe = try! device.makeComputePipelineState(function: device.makeLibrary(source: kernel, options: nil).makeFunction(name: "fill")!)
    var window: NSWindow!, layer: CAMetalLayer!, v = Variant()
    var plan: [Variant] = [], sparse: [Double] = [], dense: [Double] = [], gaps: [Double] = [], blocked: [Double] = []
    var tick: CADisplayLink?, metal: CAMetalDisplayLink?
    var left = 0, burst = 0, dropped = 0, answered = false, shade: Float = 0, lastShown = 0.0, readyAt = 0.0
    let pause = CommandLine.arguments.count > 3 ? Int(CommandLine.arguments[3])! : 430
    lazy var taps = pause > 1000 ? 12 : 25
    let frames = 90
    var flying = 0, warmLeft = 0

    func applicationDidFinishLaunching(_ n: Notification) {
        window = NSWindow(contentRect: NSRect(x: 40, y: 80, width: 300, height: 600), styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView!.wantsLayer = true
        window.orderFrontRegardless()
        let named = CommandLine.arguments.count > 2 ? Set(CommandLine.arguments[2].split(separator: ",").map(String.init)) : nil
        let used = all.filter { named?.contains($0.name) ?? true }
        for i in 0..<(Int(CommandLine.arguments[1]) ?? 1) { plan += i % 2 == 0 ? used : used.reversed() }
        start()
    }
    var covered = false, discarded = 0, phases: [Double] = [], grid = 0.0, period = 1.0 / 60, clock: CADisplayLink?
    var visible: Bool { window.occlusionState.contains(.visible) }
    /// The refreshes of the screen, to compare with the times that are reported.
    @objc func beat(_ link: CADisplayLink) {
        grid = link.targetTimestamp
        period = link.targetTimestamp - link.timestamp
        if !visible { covered = true }
    }
    func start() {
        guard !plan.isEmpty else { NSApp.terminate(nil); return }
        if clock == nil {
            clock = window.contentView!.displayLink(target: self, selector: #selector(beat))
            clock!.add(to: .main, forMode: .common)
        }
        // A covered window presents nothing. Wait until it is seen again.
        guard visible else { DispatchQueue.main.asyncAfter(deadline: .now() + 1) { self.start() }; return }
        covered = false; phases = []
        v = plan.removeFirst()
        layer?.removeFromSuperlayer()
        layer = CAMetalLayer()
        layer.device = device
        layer.pixelFormat = .bgra8Unorm
        layer.framebufferOnly = v.render
        layer.displaySyncEnabled = v.sync
        layer.maximumDrawableCount = v.drawables
        layer.isOpaque = true
        layer.frame = window.contentView!.bounds
        layer.drawableSize = CGSize(width: 600, height: 1200)
        window.contentView!.layer!.addSublayer(layer)
        sparse = []; dense = []; gaps = []; dropped = 0; left = taps
        present { _ in }
        rest()
    }
    /// Draws and submits. The answer has the time from here to the screen.
    func present(_ drawable: CAMetalDrawable? = nil, from: Double? = nil, _ done: @escaping (Double?) -> Void) {
        // Counted from before the wait for a drawable, which blocks this thread.
        let at = from ?? CACurrentMediaTime()
        defer { blocked.append((CACurrentMediaTime() - at) * 1000) }
        guard let command = queue.makeCommandBuffer(), let drawable = drawable ?? layer.nextDrawable() else { dropped += 1; done(nil); return }
        shade = shade > 0.9 ? 0 : shade + 0.07
        if v.render {
            let pass = MTLRenderPassDescriptor()
            pass.colorAttachments[0].texture = drawable.texture
            pass.colorAttachments[0].loadAction = .clear
            pass.colorAttachments[0].clearColor = MTLClearColor(red: Double(shade), green: 0.2, blue: 0.4, alpha: 1)
            command.makeRenderCommandEncoder(descriptor: pass)!.endEncoding()
        } else {
            let e = command.makeComputeCommandEncoder()!
            e.setComputePipelineState(pipe)
            e.setTexture(drawable.texture, index: 0)
            e.setBytes(&shade, length: 4, index: 0)
            e.dispatchThreads(MTLSize(width: 600, height: 1200, depth: 1), threadsPerThreadgroup: MTLSize(width: 32, height: 4, depth: 1))
            e.endEncoding()
        }
        drawable.addPresentedHandler { d in
            let shown = d.presentedTime
            DispatchQueue.main.async { if shown > 0 {
                self.lastShown = shown
                if self.burst > 0, self.grid > 0 {
                    let off = ((shown - self.grid) / self.period).remainder(dividingBy: 1) * self.period * 1000
                    self.phases.append(abs(off))
                }
            }; done(shown > 0 ? (shown - at) * 1000 : nil) }
        }
        command.present(drawable)
        command.commit()
    }
    func rest() {
        guard left > 0 else { beginBurst(); return }
        left -= 1
        DispatchQueue.main.asyncAfter(deadline: .now() + .microseconds(pause * 1000 + Int.random(in: -50_000...50_000))) { self.tap() }
    }
    func tap() {
        answered = false
        if v.warm { warmLeft = 6; tick = window.contentView!.displayLink(target: self, selector: #selector(again)); tick!.add(to: .main, forMode: .common); again() }
        if v.link { openLink() }
        DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(20)) { [self] in
            answered = true
            tick?.invalidate(); tick = nil
            if v.link { readyAt = CACurrentMediaTime(); return }
            let from = CACurrentMediaTime()
            answer(from, 8)
        }
    }
    func answer(_ from: Double, _ left: Int) {
        present(from: from) { [self] ms in
            if let ms { sparse.append(ms); rest(); return }
            dropped += 1
            if left == 0 || !visible { rest(); return }
            DispatchQueue.main.asyncAfter(deadline: .now() + max(0, grid - CACurrentMediaTime())) { self.answer(from, left - 1) }
        }
    }
    @objc func again() {
        guard !answered, flying < 2 else { return }
        guard warmLeft > 0 else { cool(); return }
        warmLeft -= 1; flying += 1
        present { ms in self.flying -= 1; if ms != nil { self.cool() } }
    }
    func cool() { if burst == 0 { tick?.invalidate(); tick = nil } }
    func openLink() {
        metal = CAMetalDisplayLink(metalLayer: layer)
        metal!.preferredFrameLatency = 1
        metal!.delegate = self
        metal!.add(to: .main, forMode: .common)
    }
    func metalDisplayLink(_ link: CAMetalDisplayLink, needsUpdate update: CAMetalDisplayLink.Update) {
        if burst > 0 { step(update.drawable); return }
        guard readyAt > 0 else { present(update.drawable) { _ in }; return }
        let from = readyAt
        readyAt = 0
        link.invalidate(); metal = nil
        present(update.drawable, from: from) { ms in if let ms { self.sparse.append(ms) } else { self.dropped += 1 }; self.rest() }
    }
    func beginBurst() {
        burst = frames; blocked = []
        if v.link { openLink() } else { tick = window.contentView!.displayLink(target: self, selector: #selector(refresh)); tick!.add(to: .main, forMode: .common) }
    }
    @objc func refresh() { step(nil) }
    func step(_ drawable: CAMetalDrawable?) {
        guard burst > 0 else { return }
        burst -= 1
        let end = burst == 0
        let before = lastShown
        present(drawable) { ms in
            if let ms { self.dense.append(ms); if before > 0 { self.gaps.append(self.lastShown) } } else { self.dropped += 1 }
            if end { self.report() }
        }
        if end { tick?.invalidate(); tick = nil; metal?.invalidate(); metal = nil }
    }
    func report() {
        if covered || !visible {
            discarded += 1
            print("{\"discarded\":\"\(v.name)\",\"reason\":\"covered\"}")
            if discarded < 40 { plan.insert(v, at: 0) }
            start(); return
        }
        func q(_ x: [Double], _ p: Double) -> Double { x.isEmpty ? -1 : (x.sorted()[min(x.count - 1, Int(p * Double(x.count)))] * 10).rounded() / 10 }
        let steps = zip(gaps, gaps.dropFirst()).map { ($1 - $0) * 1000 }
        print("{\"variant\":\"\(v.name)\",\"rest_ms\":\(pause),\"tap\":[\(q(sparse, 0.5)),\(q(sparse, 0.95))],\"n\":\(sparse.count),\"flow\":[\(q(dense, 0.5)),\(q(dense, 0.95))],\"interval\":[\(q(steps, 0.5)),\(q(steps, 0.95))],\"blocked\":[\(q(blocked, 0.5)),\(q(blocked, 0.95))],\"off_refresh\":[\(q(phases, 0.5)),\(q(phases, 0.95))],\"frames\":\(dense.count),\"dropped\":\(dropped),\"visible\":\(window.occlusionState.contains(.visible)),\"hz\":\(window.screen?.maximumFramesPerSecond ?? 0)}")
        fflush(stdout)
        start()
    }
}
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let bench = Bench()
app.delegate = bench
app.run()
