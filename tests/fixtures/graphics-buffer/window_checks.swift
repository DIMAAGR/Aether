// No app or Android boot. Only --composition requires a Metal device.
import Foundation
import UniformTypeIdentifiers
import QuartzCore
import Metal

@main
struct WindowChecks {
    // A three-pixel canvas with one premultiplied red pixel over the center.
    // The base's X byte is zero. The last column is stride padding.
    @MainActor
    static func composition() throws {
        let gpu = MTLCreateSystemDefaultDevice()!
        let library = try gpu.makeLibrary(source: AndroidWindow.presentationKernel, options: nil)
        let pipeline = try gpu.makeComputePipelineState(function: library.makeFunction(name: "present_rgbx")!)
        let queue = gpu.makeCommandQueue()!
        let desc = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm,
                                                             width: 3, height: 1, mipmapped: false)
        desc.storageMode = .shared
        desc.usage = .shaderWrite
        let output = gpu.makeTexture(descriptor: desc)!
        let base = [UInt32](repeating: 0x00c86432, count: 4)
        let layer: [UInt32] = [0x80000080, 0, 0, 0]
        for (alpha, darkness, outer, center): (Float, Float, UInt32, UInt32) in [
            (1, 0.5, 0xff643219, 0xff32198c), (1, 0, 0xffc86432, 0xff643299),
            (0, 0, 0xffc86432, 0xffc86432)
        ] {
            let command = queue.makeCommandBuffer()!
            let encoder = command.makeComputeCommandEncoder()!
            encoder.setComputePipelineState(pipeline)
            var pose = SIMD4<Float>(1, 0, 1, alpha)
            var size = SIMD2<Int32>(1, 1)
            var dim = darkness
            encoder.setBytes(base, length: 16, index: 0)
            encoder.setBytes(layer, length: 16, index: 1)
            encoder.setBytes(&pose, length: 16, index: 2)
            encoder.setBytes(&size, length: 8, index: 3)
            encoder.setBytes(&dim, length: 4, index: 4)
            encoder.setTexture(output, index: 0)
            encoder.dispatchThreads(MTLSize(width: 3, height: 1, depth: 1),
                                    threadsPerThreadgroup: MTLSize(width: 3, height: 1, depth: 1))
            encoder.endEncoding()
            command.commit()
            command.waitUntilCompleted()
            precondition(command.status == .completed)
            var pixels = [UInt32](repeating: 0, count: 3)
            output.getBytes(&pixels, bytesPerRow: 12, from: MTLRegionMake2D(0, 0, 3, 1), mipmapLevel: 0)
            print("Metal composition", pixels.map { String($0, radix: 16) })
            precondition(pixels == [outer, center, outer])
        }
    }

    @MainActor
    static func main() throws {
        // A click opens one Mac panel, soon after it.
        var click = UserClick()
        precondition(!click.consume(at: 1))
        click.release(at: 1)
        precondition(click.consume(at: 2) && !click.consume(at: 2))
        click.release(at: 1)
        precondition(!click.consume(at: 2.5) && !click.consume(at: 1))
        for scheme in ["https", "http"] {
            let text = scheme + "://example.org/path?a=b#part"
            precondition(WebHandoff.destination(text)?.absoluteString == text)
        }
        for text in ["file:///tmp", "data:text/plain,test", "custom://example.org",
                     "https://user:password@example.org", "https://example.org:443",
                     "https://example.org%40other.org", "https://bad host.org",
                     "http://localhost", "http://127.0.0.1", "http://[::1]",
                     "https://example.local", "https://example.org" + String(repeating: "a", count: 4096)] {
            precondition(WebHandoff.destination(text) == nil)
        }
        // By extension, as the Mac chooses the program.
        for (name, shown) in ["jpg": true, "png": true, "gif": true, "mp4": true, "mp3": true, "pdf": true, "txt": true,
                              "svg": false, "eps": false, "sh": false, "command": false, "py": false, "html": false,
                              "webloc": false, "app": false, "pkg": false, "dmg": false, "zip": false, "terminal": false] {
            precondition((UTType(filenameExtension: name).map(ShownFile.allowed) ?? false) == shown, name)
        }

        if CommandLine.arguments.dropFirst().first == "--composition" {
            try composition()
            return
        }
        if CommandLine.arguments.dropFirst().first == "--resize" {
            liveResize()
            return
        }
        for (full, initial, landscape) in [(SIMD2(1080, 2400), 1730, 680), (SIMD2(1200, 2667), 1920, 750)] {
            for (w, h, y) in [(300, 480, initial), (480, 480, full.x), (720, 450, landscape), (252, 560, full.y)] {
                let bounds = CGRect(x: 0, y: 0, width: w, height: h)
                precondition(PresentationArea.canvas(for: bounds, full: full) == SIMD2(full.x, y))
            }
            precondition(PresentationArea.canvas(for: .zero, full: full) == nil)
            // A video keeps the area of the window, inside the screen, and
            // never goes under the least size of a window.
            let least = CGSize(width: 220, height: 180), phone = CGSize(width: 300, height: 667)
            let wide = PresentationArea.shape(CGSize(width: 1080, height: 607), area: phone,
                                              least: least, room: CGSize(width: 1512, height: 900))
            precondition(abs(wide.width * wide.height / (300 * 667) - 1) < 0.01)
            precondition(abs(wide.width / wide.height - 1080 / 607) < 0.01)
            let cramped = PresentationArea.shape(CGSize(width: 9, height: 16), area: CGSize(width: 1400, height: 800),
                                                 least: least, room: CGSize(width: 1512, height: 832))
            precondition(cramped == CGSize(width: 450, height: 800))
            let small = PresentationArea.shape(CGSize(width: 16, height: 9), area: CGSize(width: 220, height: 180),
                                               least: least, room: CGSize(width: 1512, height: 900))
            precondition(small.height == 180)
        }
        for order: [DisplayReceipt.Signal] in [[.display(42), .gpu(true)], [.gpu(true), .display(42)]] {
            var receipt = DisplayReceipt()
            precondition(receipt.accept(order[0]) == .wait)
            precondition(receipt.accept(order[1]) == .presented(42))
            precondition(receipt.accept(.display(42)) == .fail)
        }
        for invalid: [DisplayReceipt.Signal] in [[.display(42), .gpu(false)], [.gpu(true), .gpu(true)],
                                               [.display(1), .display(2)], [.gpu(true), .display(.nan)]] {
            var receipt = DisplayReceipt()
            precondition(receipt.accept(invalid[0]) == .wait)
            precondition(receipt.accept(invalid[1]) == .fail)
            precondition(receipt.accept(.gpu(true)) == .fail)
        }
        var dropped = DisplayReceipt()
        precondition(dropped.accept(.display(0)) == .wait)
        precondition(dropped.accept(.gpu(true)) == .dropped)
        print("Metal receipt: both callback orders, failed command, late, duplicate, NaN and dropped")
        for presented in [false, true] {
            precondition(DropRetry.after(8, visible: true, presented: presented) == .retry(7))
            precondition(DropRetry.after(1, visible: true, presented: presented) == .fail)
        }
        precondition(DropRetry.after(8, visible: false, presented: false) == .retry(7))
        precondition(DropRetry.after(1, visible: false, presented: false) == .awaitVisible)
        precondition(DropRetry.after(1, visible: false, presented: true) == .awaitVisible)
        precondition(DropRetry.after(8, visible: false, presented: true) == .awaitVisible)
        precondition(DropRetry.after(1, visible: true, presented: false, dark: true) == .retry(1))
        precondition(DropRetry.after(1, visible: false, presented: true, dark: true) == .awaitVisible)
        print("Drop retry: visible and first-frame drops spend the budget, later occluded drops and a dark display wait")
        for scale in [1.0, 2.0] {
            let bounds = CGRect(x: 0, y: 0, width: 600 * scale, height: 400 * scale)
            let view = PresentationArea(bounds: bounds, size: CGSize(width: 1200, height: 1200))!
            precondition(view.rect == CGRect(x: 100 * scale, y: 0, width: 400 * scale, height: 400 * scale))
            precondition(!view.rect.contains(CGPoint(x: 90 * scale, y: 100 * scale)))
            precondition(view.position(CGPoint(x: 300 * scale, y: 300 * scale)) == (16384 << 16 | 32768))
            precondition(view.position(CGPoint(x: -1, y: -1)) == (65535 << 16))
        }
        precondition(PresentationArea(bounds: .zero, size: CGSize(width: 1, height: 1)) == nil)
        print("Coordinates: 1x, 2x, margins, clamping and empty window")
    }

    // Render an opaque marker offscreen. Blank margins have alpha zero.
    // Exercise the presenter's actual Core Animation layout without using
    // the desktop, a screen recording permission or a running Android app.
    private static func liveResize() {
        let colors = CGColorSpaceCreateDeviceRGB()
        func context(_ w: Int, _ h: Int) -> CGContext {
            CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 4*w,
                      space: colors, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        }
        let src = context(90, 200)
        src.setFillColor(CGColor(gray: 1, alpha: 1))
        src.fill(CGRect(x: 0, y: 0, width: 90, height: 200))
        let marker = src.makeImage()!
        let layer = CALayer()
        layer.contents = marker
        layer.masksToBounds = true
        var sizes = [(252,560,1200,2667), (480,480,1200,1200), (720,450,1200,750),
                     (1280,720,1200,680), (220,900,650,2667), (252,560,1200,2667)]
        // Reproduce the eight acknowledged Canvas targets from the manual
        // drag after scroll in 402ad1a3ad. Preserve the aspect ratios, using
        // a fixed synthetic width. Return to portrait without a new session.
        for h in [2480, 1350, 1340, 1330, 980, 600, 650, 680] {
            sizes.append((480, h * 2 / 5, 1200, h))
        }
        sizes.append(sizes[0])
        func filled(_ w: Int, _ h: Int, _ scale: Int) -> Bool {
            let dst = context(w*scale,h*scale)
            dst.scaleBy(x: CGFloat(scale), y: CGFloat(scale))
            layer.render(in: dst)
            let data = dst.data!.assumingMemoryBound(to: UInt8.self)
            let width = w*scale, height = h*scale
            for x in [2, width/2, width-3] {
                for y in [2, height/2, height-3] {
                    if data[4*(y*width+x)+3] < 250 { return false }
                }
            }
            return true
        }
        for scale in [1,2] {
            layer.contentsScale = CGFloat(scale)
            for (w,h,x,y) in sizes {
                let bounds = CGRect(x: 0, y: 0, width: w, height: h)
                precondition(PresentationArea.canvas(for: bounds, full: SIMD2(1200, 2667)) == SIMD2(x,y))
                PresentationArea.layout(layer, in: bounds, waiting: true)
                precondition(layer.frame == bounds && layer.contentsGravity == .resizeAspectFill)
                precondition(filled(w,h,scale), "uncovered edge during live resize")
                PresentationArea.layout(layer, in: bounds, waiting: false)
                precondition(layer.contentsGravity == .resizeAspect)
                if w == 480 { precondition(!filled(w,h,scale), "negative control missed empty margins") }
                let viewport = PresentationArea(bounds: bounds, size: CGSize(width: x, height: y))!
                let center = viewport.position(CGPoint(x: bounds.midX, y: bounds.midY))
                precondition(abs(Int(center >> 16) - 32768) <= 1 && abs(Int(center & 65535) - 32768) <= 1)
            }
        }
        print("Resize: \(sizes.count * 2) transitions at 1x and 2x, edges, negative control, portrait return and centered input")
    }
}
