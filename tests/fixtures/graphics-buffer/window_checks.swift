// No app or Android boot. Only --composition requires a Metal device.
import Foundation
import UniformTypeIdentifiers
import QuartzCore
import Metal

@main
struct WindowChecks {
    // A three-pixel canvas with one premultiplied red pixel over the center.
    // The base's X byte is zero. The last column is stride padding.
    /// The answers of this window over a fixed grid, for the one in Rust
    /// (window_vectors.txt). Numbers are written as bits, without rounding.
    @MainActor
    static func vectors() {
        func bits(_ values: [CGFloat]) -> String {
            values.map { String(Double($0).bitPattern, radix: 16) }.joined(separator: " ")
        }
        func parts(_ r: CGRect) -> [CGFloat] { [r.origin.x, r.origin.y, r.width, r.height] }
        func parts(_ s: CGSize) -> [CGFloat] { [s.width, s.height] }
        func flag(_ value: Bool) -> String { value ? "1" : "0" }

        // Every printable character in each part of an address, and the hosts
        // that say where the page is.
        var pages = ["", "https", "https:", "https:/", "https://", "https:///", "HTTPS://EXAMPLE.ORG/A", "Http://a.bc",
                     "ftp://example.org", "javascript:alert(1)", " https://example.org", "https://example.org ",
                     "https://example.org/é", "https://example.org/a\nb", "https:example.org", "//example.org",
                     "https://example.org/%", "https://example.org/%4", "https://example.org/%zz", "https://example.org/%20",
                     "https://example.org?a=b#c", "https://example.org#a#b", "https://example.org//a://b",
                     "https://user@example.org", "https://:@example.org", "https://example.org:", "https://example.org:80/"]
        for host in ["a.b", "a.bc", "a.b1", "a.1b", "a..bc", ".a.bc", "a.bc.", "-a.bc", "a-.bc", "a-b.bc", "a.b-c", "a_b.cd",
                     "1.2.3.4", "x.local", "x.LOCAL", "x.localhost", "x.internal", "x.locals", "localhost", "org", "xn--a.org",
                     "xn--bcher-kva.org", "www.XN--bcher-kva.org", "a.xn--p1ai", "ab--c.org", "xn-a.org",
                     "%61.org", "a%2eorg", "[::1]", String(repeating: "a", count: 63) + ".org", String(repeating: "a", count: 64) + ".org",
                     String(repeating: "ab.", count: 83) + "orgs", String(repeating: "ab.", count: 83) + "orgsa"] {
            pages.append("https://" + host)
            pages.append("http://" + host + "/path")
        }
        for code in 33...126 {
            let c = String(UnicodeScalar(UInt8(code)))
            pages += ["https://example.org/a\(c)b", "https://example.org/?a\(c)b", "https://example.org/#a\(c)b",
                      "https://exa\(c)mple.org/", "https://example.org\(c)", "https\(c)://example.org"]
        }
        for extra in [4075, 4076] { pages.append("https://example.org/" + String(repeating: "a", count: extra)) }
        for page in pages {
            let hex = page.utf8.map { String(format: "%02x", $0) }.joined()
            print("web", "x" + hex, "=", flag(WebHandoff.destination(page) != nil))
        }

        for kind in UInt8(1)...20 where kind != 13 { print("keeps", kind, "=", flag(UserClick.keepsFiles(kind))) }

        let signals: [DisplayReceipt.Signal] = [.gpu(true), .gpu(false), .display(42.5), .display(0),
                                                .display(-1), .display(.nan), .display(.infinity)]
        for a in signals { for b in signals { for c in signals {
            var receipt = DisplayReceipt(), asked: [String] = [], told: [String] = []
            for signal in [a, b, c] {
                switch signal {
                case .gpu(let ok): asked.append("gpu:" + flag(ok))
                case .display(let at): asked.append("display:" + bits([at]))
                }
                switch receipt.accept(signal) {
                case .wait: told.append("wait")
                case .fail: told.append("fail")
                case .dropped: told.append("dropped")
                case .presented(let at): told.append("presented:" + bits([at]))
                }
            }
            print("receipt", asked.joined(separator: " "), "=", told.joined(separator: " "))
        } } }
        for attempts in [0, 1, 2, 8] { for state in 0..<8 {
            let (visible, presented, dark) = (state & 1 != 0, state & 2 != 0, state & 4 != 0)
            let told: String
            switch DropRetry.after(attempts, visible: visible, presented: presented, dark: dark) {
            case .retry(let left): told = "retry:\(left)"
            case .awaitVisible: told = "await"
            case .fail: told = "fail"
            }
            print("drop", attempts, flag(visible), flag(presented), flag(dark), "=", told)
        } }
        for refresh in [1.0 / 60, 1.0 / 120] { for limit in [0.2, 0.7, 3.0] {
            var rest = RestLimit(), asked: [String] = [], told: [CGFloat] = []
            for seconds in [0.05, .nan, 0.3, 4, .infinity, 0.11, -1, 0.6, 2.9, 0.7, 0.15, 3.1, 0.09, 1, 0.25] {
                let dropped = seconds > limit
                rest.learn(seconds, dropped: dropped, refresh: refresh)
                asked.append(bits([seconds]) + " " + flag(dropped))
                told.append(rest.seconds)
            }
            // A drop below the limit and an image above it are the ones that teach.
            for seconds in [0.5, 0.2, 5, 0.12, 0.4] {
                let dropped = seconds < 1
                rest.learn(seconds, dropped: dropped, refresh: refresh)
                asked.append(bits([seconds]) + " " + flag(dropped))
                told.append(rest.seconds)
            }
            print("rest", bits([refresh]), asked.joined(separator: " "), "=", bits(told))
        } }
        let places = [CGRect(x: 0, y: 0, width: 600, height: 400), CGRect(x: 3.5, y: -7.25, width: 333, height: 701.5),
                      CGRect(x: 0, y: 0, width: 1, height: 9000), .zero, CGRect(x: 0, y: 0, width: 0, height: 5),
                      CGRect(x: 0, y: 0, width: CGFloat.nan, height: 5)]
        let contents = [CGSize(width: 1080, height: 2400), CGSize(width: 1200, height: 1200), CGSize(width: 641, height: 479),
                        CGSize(width: 1, height: 1), .zero, CGSize(width: CGFloat.nan, height: 1)]
        for place in places { for content in contents {
            let area = PresentationArea(bounds: place, size: content)
            print("fit", bits(parts(place) + parts(content)), "=", area.map { bits(parts($0.rect)) } ?? "-")
            for point in [CGPoint(x: 0, y: 0), CGPoint(x: 300, y: 200), CGPoint(x: -5, y: 9999), CGPoint(x: 299.99, y: 0.01),
                          CGPoint(x: 123.456, y: 345.678)] {
                print("position", bits(parts(place) + parts(content) + [point.x, point.y]), "=",
                      area.map { String($0.position(point)) } ?? "-")
            }
            for scale in [1.0, 2.0] where place.width > 0 && content.width > 0 {
                print("rect", bits(parts(place) + parts(content) + [scale]), "=",
                      bits(parts(PresentationArea.desktopRect(place, content, scale: scale))))
            }
        } }
        for text in ["", "x", "xx", "1200x800x2", "1200x800x1", "1201x800x2", "1201x800x1", "4096x4096x2", "4098x800x2",
                     "240x240x1", "239x240x1", "1200x800x0", "1200x800x3", "1200x800", "1200x800x2x", "1200x800x2x1",
                     "-1200x800x1", "+1200x800x1", "1200.0x800x1", "99999999999999999999x800x1", "0x4b0x1", "1200X800X1"] {
            let told = PresentationArea.parseDesktop(text).map { "\($0.extent.x) \($0.extent.y) \(Int($0.scale))" }
            print("desktop", text, "=", told ?? "-")
        }
        for (screen, content) in [(CGSize(width: 1440, height: 900), CGSize(width: 600, height: 400)),
                                  (CGSize(width: 2048, height: 900), CGSize(width: 600, height: 400)),
                                  (CGSize(width: 2049, height: 900), CGSize(width: 600, height: 400)),
                                  (CGSize(width: 1440, height: 900), CGSize(width: 600, height: 2500))] {
            for initial in [1.0, 2.0] {
                print("sampling", bits(parts(screen) + parts(content) + [initial]), "=",
                      bits([PresentationArea.sampling(screen: screen, content: content, initial: initial)]))
            }
        }
        // Every character of the first planes that a key could type, and the
        // accents that come apart. No answer is written once for each group.
        let content = AndroidContent(frame: CGRect(x: 0, y: 0, width: 600, height: 400))
        func told(_ character: Character, _ shift: Bool) -> String {
            content.strokes(character, shift: shift)?.map { String($0) }.joined(separator: " ") ?? "-"
        }
        func name(_ character: Character) -> String {
            character.unicodeScalars.map { String($0.value, radix: 16) }.joined(separator: "+")
        }
        var silent: [String] = []
        for value in [0x01...0x7f, 0xa0...0x24f, 0x1e00...0x1eff, 0x2010...0x2030, 0x20ac...0x20ac, 0xf6ff...0xf705].joined() {
            let character = Character(UnicodeScalar(UInt32(value))!)
            if told(character, false) == "-" { silent.append(name(character)); continue }
            print("strokes", name(character), "0 =", told(character, false))
            if value < 0x80 || value > 0xf000 { print("strokes", name(character), "1 =", told(character, true)) }
        }
        for text in ["e\u{301}", "q\u{303}", "z\u{300}", "é\u{301}", "1\u{301}", "e\u{327}", "\u{1f600}", "a\u{308}\u{301}"] {
            print("strokes", name(Character(text)), "0 =", told(Character(text), false))
        }
        print("silent", silent.joined(separator: " "), "= -")
        for precise in [true, false] { for pixels in [1200.0, 641.0] {
            let view = AndroidContent(frame: CGRect(x: 0, y: 0, width: 600, height: 400))
            view.presentedSize = CGSize(width: pixels, height: 800)
            var asked: [String] = [], sent: [String] = []
            let area = PresentationArea(bounds: view.bounds, size: view.presentedSize!)!.rect
            for (x, y, dx, dy) in [(300, 200, 0.0, 0.2), (300, 200, 0, 0.2), (300, 200, 0, 0.2), (300.5, 199, -3.75, 9.5),
                                   (300, 200, 0.1, -0.1), (area.minX, area.minY, 1, 1), (area.maxX, 10, 1, 1),
                                   (300, area.maxY, 1, 1), (-1, -1, 5, 5), (300, 200, 900, -900), (300, 200, 0, 1),
                                   (300, 200, 40000, 0), (300, 200, 0, 1.5), (300, 200, 0, 0)] {
                var message = "-"
                view.deliver = { message = String($0) }
                view.scroll(view.convert(NSPoint(x: x, y: y), to: nil), dx, dy, precise)
                asked.append(bits([x, y, dx, dy]))
                sent.append(message)
            }
            print("wheel", flag(precise), bits([pixels] + parts(area)), asked.joined(separator: " "), "=", sent.joined(separator: " "))
        } }
        for size in [CGSize(width: 600, height: 400), CGSize(width: 100, height: 119.7), CGSize(width: 1500.25, height: 5000),
                     CGSize(width: 333.25, height: 333.75), .zero, CGSize(width: -4, height: 9),
                     CGSize(width: CGFloat.infinity, height: 9), CGSize(width: 9, height: CGFloat.nan)] {
            for limit in [SIMD2(3840, 2560), SIMD2(240, 4096)] { for scale in [1.0, 2.0] {
                // CGRect reads a negative side as a positive one.
                let bounds = CGRect(origin: .zero, size: size)
                let told = PresentationArea.desktopCanvas(bounds, limit: limit, scale: scale)
                print("canvas", bits([bounds.width, bounds.height]), limit.x, limit.y, bits([scale]), "=", told.map { "\($0.x) \($0.y)" } ?? "-")
            } }
        }
        for video in [CGSize(width: 1080, height: 607), CGSize(width: 9, height: 16), CGSize(width: 16, height: 9)] {
            for area in [CGSize(width: 480, height: 1066), CGSize(width: 1400, height: 800), CGSize(width: 220, height: 180)] {
                for room in [CGSize(width: 1440, height: 875), CGSize(width: 700, height: 420)] {
                    let least = CGSize(width: 240, height: 240)
                    print("video", bits(parts(video) + parts(area) + parts(least) + parts(room)), "=",
                          bits(parts(PresentationArea.shape(video, area: area, least: least, room: room))))
                }
            }
        }
    }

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
            for at in 5..<11 { encoder.setBytes(layer, length: 16, index: at) }
            encoder.setBytes([SIMD4<Float>](repeating: .zero, count: 6), length: 96, index: 11)
            encoder.setBytes([SIMD2<Int32>](repeating: .zero, count: 6), length: 48, index: 12)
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

    /// Frames of several layers against the same sum done here, one pixel at a
    /// time, with a panel over some of them.
    @MainActor
    static func layers() throws {
        let (w, h) = (60, 80), gpu = MTLCreateSystemDefaultDevice()!
        let library = try gpu.makeLibrary(source: AndroidWindow.presentationKernel, options: nil)
        let pipeline = try gpu.makeComputePipelineState(function: library.makeFunction(name: "present_layers")!)
        let queue = gpu.makeCommandQueue()!
        func texture(_ usage: MTLTextureUsage) -> MTLTexture {
            let desc = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: w, height: h, mipmapped: false)
            desc.storageMode = .shared
            desc.usage = usage
            return gpu.makeTexture(descriptor: desc)!
        }
        // Premultiplied BGRA, from the top. The texture has its rows from the bottom.
        func noise(_ seed: UInt32) -> ([SIMD4<Float>], MTLTexture) {
            var bytes = [UInt8](repeating: 0, count: w * h * 4), pixels: [SIMD4<Float>] = []
            for y in 0..<h {
                for x in 0..<w {
                    let n = (UInt32(x) &* 7919 &+ UInt32(y) &* 104_729 &+ seed) &* 2_654_435_761
                    let a = n >> 24
                    let c = [n & 255, n >> 8 & 255, n >> 16 & 255].map { $0 * a / 255 }
                    let at = ((h - 1 - y) * w + x) * 4
                    for (i, v) in [c[2], c[1], c[0], a].enumerated() { bytes[at + i] = UInt8(v) }
                    pixels.append(SIMD4(Float(c[0]), Float(c[1]), Float(c[2]), Float(a)) / 255)
                }
            }
            let out = texture(.shaderRead)
            out.replace(region: MTLRegionMake2D(0, 0, w, h), mipmapLevel: 0, withBytes: bytes, bytesPerRow: w * 4)
            return (pixels, out)
        }
        let sources = [noise(1), noise(99)]
        func layer(_ picture: Int32, frame: [Float], clip: [Int32], crop: [Int32], alpha: Float = 1, opaque: Bool = false) -> Layer {
            var wire = AetherLayer()
            wire.token = picture < 0 ? 0 : 7
            wire.flags = picture < 0 ? AETHER_LAYER_COLOR : opaque ? AETHER_LAYER_OPAQUE : 0
            wire.color = picture < 0 ? 0xff30_90c0 : 0
            wire.frame = (frame[0], frame[1], frame[2], frame[3])
            wire.clip = (clip[0], clip[1], clip[2], clip[3])
            wire.crop = (crop[0], crop[1], crop[2], crop[3])
            wire.alpha = alpha
            return Layer(wire, picture: picture)
        }
        let all: [Int32] = [0, 0, 60, 80], whole: [Float] = [0, 0, 60, 80]
        let cases: [(String, [Layer], Bool)] = [
            ("one over another", [layer(0, frame: whole, clip: all, crop: all, opaque: true), layer(1, frame: whole, clip: all, crop: all)], false),
            ("opaque over another", [layer(0, frame: whole, clip: all, crop: all, opaque: true),
                                     layer(1, frame: whole, clip: all, crop: all, alpha: 0.5, opaque: true)], false),
            ("half clear", [layer(0, frame: whole, clip: all, crop: all, alpha: 0.5, opaque: true)], false),
            ("a color and a part", [layer(-1, frame: whole, clip: all, crop: all, alpha: 0.75),
                                    layer(1, frame: [-13, 41, 47, 121], clip: [0, 41, 47, 80], crop: all)], false),
            ("scaled and cut", [layer(0, frame: whole, clip: all, crop: all, opaque: true),
                                layer(1, frame: [7, 9, 61, 48], clip: [10, 9, 50, 33], crop: [12, 4, 48, 56], alpha: 0.8)], false),
            ("one texel", [layer(1, frame: whole, clip: all, crop: [5, 6, 6, 7])], false),
            ("the same twice", [layer(0, frame: whole, clip: all, crop: all), layer(0, frame: [3, 3, 63, 83], clip: [3, 3, 60, 80], crop: all)], false),
            ("under a dialog", [layer(0, frame: whole, clip: all, crop: all), layer(1, frame: whole, clip: all, crop: all)], true),
        ]
        for (name, layers, dialog) in cases {
            let output = texture([.shaderWrite, .shaderRead])
            let command = queue.makeCommandBuffer()!, encoder = command.makeComputeCommandEncoder()!
            encoder.setComputePipelineState(pipeline)
            var pose = dialog ? SIMD4<Float>(20, 30, 1, 1) : .zero, size = SIMD2<Int32>(4, 4), dim: Float = dialog ? 0.5 : 0
            var count = Int32(layers.count)
            encoder.setBytes(layers, length: MemoryLayout<Layer>.stride * layers.count, index: 0)
            for at in 0..<7 { encoder.setBytes([UInt32](repeating: 0x8000_0080, count: 16), length: 64, index: at == 0 ? 1 : 4 + at) }
            encoder.setBytes(&pose, length: 16, index: 2)
            encoder.setBytes(&size, length: 8, index: 3)
            encoder.setBytes(&dim, length: 4, index: 4)
            encoder.setBytes([SIMD4<Float>](repeating: .zero, count: 6), length: 96, index: 11)
            encoder.setBytes([SIMD2<Int32>](repeating: .zero, count: 6), length: 48, index: 12)
            encoder.setBytes(&count, length: 4, index: 13)
            for (at, source) in sources.enumerated() { encoder.setTexture(source.1, index: 1 + at) }
            encoder.setTexture(output, index: 0)
            encoder.dispatchThreads(MTLSize(width: w, height: h, depth: 1), threadsPerThreadgroup: MTLSize(width: 8, height: 8, depth: 1))
            encoder.endEncoding()
            command.commit()
            command.waitUntilCompleted()
            precondition(command.status == .completed)
            var pixels = [UInt8](repeating: 0, count: w * h * 4)
            output.getBytes(&pixels, bytesPerRow: w * 4, from: MTLRegionMake2D(0, 0, w, h), mipmapLevel: 0)
            var worst: Float = 0
            for y in 0..<h {
                for x in 0..<w {
                    var rgb = SIMD4<Float>.zero
                    for l in layers where x >= l.clip.x && x < l.clip.z && y >= l.clip.y && y < l.clip.w {
                        var c = l.color
                        if l.picture >= 0 {
                            func axis(_ at: Float, _ from: Float, _ to: Float, _ low: Float, _ high: Float) -> (Int, Int, Float) {
                                let p = min(max(low + (at + 0.5 - from) * (high - low) / (to - from) - 0.5, low), high - 1)
                                let first = p.rounded(.down)
                                return (Int(first), min(Int(first) + 1, Int(high) - 1), p - first)
                            }
                            let (x0, x1, fx) = axis(Float(x), l.frame.x, l.frame.z, l.crop.x, l.crop.z)
                            let (y0, y1, fy) = axis(Float(y), l.frame.y, l.frame.w, l.crop.y, l.crop.w)
                            let from = sources[Int(l.picture)].0
                            let top = from[y0 * w + x0] * (1 - fx) + from[y0 * w + x1] * fx
                            let bottom = from[y1 * w + x0] * (1 - fx) + from[y1 * w + x1] * fx
                            c = top * (1 - fy) + bottom * fy
                            c.w = max(c.w, l.opaque)
                        }
                        rgb = c * l.alpha + rgb * (1 - c.w * l.alpha)
                    }
                    if dialog {
                        rgb *= 0.5
                        if (20..<24).contains(x) && (30..<34).contains(y) {
                            rgb = SIMD4(128, 0, 0, 128) / 255 + rgb * (1 - 128 / 255)
                        }
                    }
                    let at = (y * w + x) * 4
                    let seen = SIMD4(Float(pixels[at + 2]), Float(pixels[at + 1]), Float(pixels[at]), 0)
                    let off = seen - rgb * 255
                    worst = max(worst, abs(off.x), abs(off.y), abs(off.z))
                    precondition(pixels[at + 3] == 255)
                }
            }
            print("Metal layers, \(name): off by \(worst) of 255")
            precondition(worst <= 1.5)
        }
    }

    @MainActor
    static func main() throws {
        if CommandLine.arguments.dropFirst().first == "--resize" {
            liveResize()
            return
        }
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

        if CommandLine.arguments.dropFirst().first == "--vectors" { return vectors() }
        if CommandLine.arguments.dropFirst().first == "--composition" {
            try composition()
            try layers()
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
        var rest = RestLimit()
        let first = rest.seconds
        for (seconds, dropped) in [(first / 2, false), (first * 2, true), (0, true), (0.09, true), (.nan, true), (-1, true), (.infinity, false)] {
            rest.learn(seconds, dropped: dropped, refresh: 1 / 60)
            precondition(rest.seconds == first) // as expected, or no rest at all, as in an animation
        }
        rest.learn(3, dropped: false, refresh: 1 / 60)
        precondition(rest.seconds < 1) // one image does not undo the guess
        // A Mac that drops after 200 ms, and one that keeps showing for 3 s.
        for limit in [0.2, 3.0] {
            var rest = RestLimit()
            for i in 0..<400 { let r = 0.05 + Double(i % 80) * 0.05; rest.learn(r, dropped: r > limit, refresh: 1 / 60) }
            precondition(rest.seconds < limit + 0.06 && rest.seconds > limit * 0.75, "\(rest.seconds)")
        }
        print("Rest limit: learned from what the system drops and takes")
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
        for scale in [1, 2] {
            let desktop = CALayer()
            desktop.contentsScale = CGFloat(scale)
            let initial = CGSize(width: 600, height: 1334)
            for (w,h,x,y) in [(300,667,600,1334), (720,667,1440,1334), (600,700,1200,1400),
                              (1200,800,2400,1600), (408,982,816,1964), (1440,900,2880,1800),
                              (1920,1280,3840,2560), (2048,1400,3840,2560), (300,667,600,1334)] {
                let bounds = CGRect(x: 0, y: 0, width: w, height: h)
                precondition(PresentationArea.desktopCanvas(bounds, limit: SIMD2(3840,2560)) == SIMD2(x,y))
                PresentationArea.desktopLayout(desktop, in: bounds, pixels: initial)
                precondition(desktop.frame.size == CGSize(width: 300, height: 667))
                precondition(desktop.contentsGravity == .topLeft && desktop.contentsScale == 2)
                let pixels = CGSize(width: x, height: y)
                PresentationArea.desktopLayout(desktop, in: bounds, pixels: pixels)
                let area = PresentationArea(bounds: desktop.frame, size: pixels)!
                precondition(area.rect.width * 2 == pixels.width && area.rect.height * 2 == pixels.height)
                precondition(area.position(CGPoint(x: bounds.midX, y: bounds.midY)) == (32768 << 16 | 32768))
                if w == 2048 {
                    precondition(!area.rect.contains(CGPoint(x: 10, y: 10)))
                } else {
                    precondition(area.rect == bounds, "unexpected desktop margins")
                }
                let bytes = (((x + 3) & ~3) * y * 4 + 16383) & ~16383
                precondition(aether_base_pixels(Int32(x), Int32(y), off_t(bytes)) != 0)
                precondition(aether_base_pixels(Int32(x), Int32(y), off_t(bytes - 1)) == 0)
            }
        }
        precondition(aether_base_pixels(8192, 500, 16384000) == 0)
        // A dialog can cover the largest window, with its shadow around it.
        precondition(aether_pixel_size(3840, 2560, 39321600) != 0)
        precondition(aether_pixel_size(4608, 4608, 84934656) != 0)
        precondition(aether_pixel_size(4612, 4608, 85016576) == 0)
        let laptop = CGSize(width: 1470, height: 956)
        let monitor = CGSize(width: 3840, height: 2160)
        let initial = CGSize(width: 300, height: 667)
        for (screen, expected) in [(laptop, 2.0), (monitor, 1.0), (laptop, 2.0)] {
            let sample = PresentationArea.sampling(screen: screen, content: initial, initial: 2)
            precondition(sample == CGFloat(expected))
            let bounds = CGRect(origin: .zero, size: screen)
            let target = PresentationArea.desktopCanvas(bounds, limit: SIMD2(4096,4096), scale: sample)!
            let pixels = CGSize(width: target.x, height: target.y)
            precondition(PresentationArea.desktopRect(bounds, pixels, scale: sample) == bounds)
            let pending = CALayer()
            PresentationArea.desktopLayout(pending, in: bounds, pixels: CGSize(width: 600, height: 1334),
                                           scale: 2, waiting: true)
            precondition(pending.frame.minX == 0 && pending.frame.maxY == bounds.maxY && pending.frame.size == initial)
        }
        precondition(PresentationArea.desktopCanvas(.zero, limit: SIMD2(3840,2560)) == nil)
        for text in ["", "x", "1", "8192x1080", "240x-1", "300x301", "100x200x300"] {
            precondition(PresentationArea.parseDesktop(text) == nil)
        }
        for (w,h,s) in [(1920,1080,2), (2560,1440,1), (3840,2160,1), (2160,3840,1),
                        (1022,1014,2), (1128,1039,2), (1920,1280,2)] {
            let profile = PresentationArea.parseDesktop("\(w*s)x\(h*s)x\(s)")!
            let bounds = CGRect(x: 0, y: 0, width: w, height: h)
            let canvas = PresentationArea.desktopCanvas(bounds, limit: profile.extent, scale: profile.scale)!
            precondition(canvas == SIMD2(w*s,h*s))
            let pixels = CGSize(width: canvas.x, height: canvas.y)
            precondition(PresentationArea.desktopRect(bounds, pixels, scale: profile.scale) == bounds)
            let bytes = (((canvas.x + 3) & ~3) * canvas.y * 4 + 16383) & ~16383
            precondition(aether_base_pixels(Int32(canvas.x), Int32(canvas.y), off_t(bytes)) != 0)
        }
        print("Desktop: fixed pixel scale, independent dimensions, return and input at 1x and 2x")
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
