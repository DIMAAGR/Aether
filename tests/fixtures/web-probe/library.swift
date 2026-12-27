// AET-226. The library that draws web pages, asked through its channel as the
// session does. No window is shown. The only server is one of this test, in this
// Mac, and it must receive nothing: a page of an app is not of this Mac.
// usage: library AETHER_WEB_DYLIB
import AppKit

setvbuf(stdout, nil, _IONBF, 0)
NSApplication.shared.setActivationPolicy(.prohibited)

final class Channel {
    let fd: Int32
    var heard: [(kind: Int, page: Int, request: Int, body: [String: Any])] = []
    private var bytes = Data(), partial = Data()
    private let writer = DispatchQueue(label: "writer")
    init(_ fd: Int32) { self.fd = fd }

    func say(_ kind: Int, _ page: Int, _ request: Int, _ body: [String: Any], pieces: Int = 1) {
        let all = try! JSONSerialization.data(withJSONObject: body)
        let step = min(200_000, max(1, all.count / pieces))
        var at = 0
        while at < all.count {
            let end = min(all.count, at + step)
            var packet = Data()
            for n in [kind, page, request, end < all.count ? 1 : 0, end - at] {
                withUnsafeBytes(of: UInt32(n).littleEndian) { packet.append(contentsOf: $0) }
            }
            packet.append(all[at..<end])
            let (fd, ready) = (fd, packet)
            // The other end reads in the main thread of this same process.
            writer.async { ready.withUnsafeBytes { _ = write(fd, $0.baseAddress!, $0.count) } }
            at = end
        }
    }

    /// Runs the main thread until a message is there, answering the bridge.
    func wait(_ kind: Int, _ page: Int = 1, for seconds: Double = 15,
              where good: ([String: Any]) -> Bool = { _ in true }) -> [String: Any]? {
        let limit = Date(timeIntervalSinceNow: seconds)
        while true {
            if let at = heard.firstIndex(where: { $0.kind == kind && $0.page == page && good($0.body) }) {
                var body = heard.remove(at: at)
                body.body["request"] = body.request
                return body.body
            }
            if Date() > limit { return nil }
            RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.01))
            read()
        }
    }

    private func read() {
        var piece = [UInt8](repeating: 0, count: 65536)
        while true {
            let size = recv(fd, &piece, piece.count, MSG_DONTWAIT)
            if size <= 0 { break }
            bytes.append(contentsOf: piece[..<size])
        }
        while bytes.count >= 20 {
            let head = bytes.withUnsafeBytes { raw in
                (0..<5).map { Int(raw.loadUnaligned(fromByteOffset: $0 * 4, as: UInt32.self)) }
            }
            guard bytes.count >= 20 + head[4] else { return }
            partial.append(bytes.dropFirst(20).prefix(head[4]))
            bytes = Data(bytes.dropFirst(20 + head[4]))
            if head[3] != 0 { continue }
            let body = (try? JSONSerialization.jsonObject(with: partial)) as? [String: Any] ?? [:]
            partial = Data()
            if head[0] == 70 { say(13, head[1], head[2], answer(body)) }
            heard.append((head[0], head[1], head[2], body))
        }
    }

    /// The object that the test lends: `echo` and `add`, and one that fails.
    private func answer(_ question: [String: Any]) -> [String: Any] {
        let given = question["arguments"] as? [Any] ?? []
        switch question["method"] as? String {
        case "echo": return ["value": given.first ?? NSNull()]
        case "add": return ["value": (given[0] as! Double) + (given[1] as! Double)]
        case "nothing": return [:]
        default: return ["error": "Java exception was raised during method invocation"]
        }
    }
}

var failures = 0
func check(_ name: String, _ good: Bool, _ seen: Any? = nil) {
    print("\(good ? "PASS" : "FAIL") \(name)" + (good ? "" : " saw=\(String(describing: seen))"))
    if !good { failures += 1 }
}

// A server of this Mac. A page of an app must never reach it.
var hits = 0
let server = socket(AF_INET, SOCK_STREAM, 0)
var address = sockaddr_in()
address.sin_family = sa_family_t(AF_INET)
address.sin_addr.s_addr = inet_addr("127.0.0.1")
var length = socklen_t(MemoryLayout<sockaddr_in>.size)
withUnsafeMutablePointer(to: &address) { raw in
    raw.withMemoryRebound(to: sockaddr.self, capacity: 1) {
        guard bind(server, $0, length) == 0, listen(server, 8) == 0, getsockname(server, $0, &length) == 0 else { exit(2) }
    }
}
let port = UInt16(bigEndian: address.sin_port)
Thread.detachNewThread {
    while true {
        let client = accept(server, nil, nil)
        if client < 0 { return }
        DispatchQueue.main.async { hits += 1 }
        close(client)
    }
}

let library = dlopen(CommandLine.arguments[1], RTLD_NOW)!
typealias Start = @convention(c) (Int32, UnsafeMutableRawPointer) -> Void
typealias Place = @convention(c) (Double, Double, Double, Double, Double) -> Void
typealias Stop = @convention(c) () -> Void
let start = unsafeBitCast(dlsym(library, "aether_web_start")!, to: Start.self)
let place = unsafeBitCast(dlsym(library, "aether_web_layout")!, to: Place.self)
let stop = unsafeBitCast(dlsym(library, "aether_web_stop")!, to: Stop.self)

/// One session: the library has one at a time, as a window does.
func session(_ internet: Bool, _ body: (Channel, NSView) -> Void) {
    var ends: [Int32] = [0, 0]
    guard socketpair(AF_UNIX, SOCK_STREAM, 0, &ends) == 0 else { exit(2) }
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 400, height: 600), styleMask: [.titled],
                          backing: .buffered, defer: true)
    window.isReleasedWhenClosed = false
    let view = window.contentView!
    view.wantsLayer = true
    start(ends[0], Unmanaged.passUnretained(view).toOpaque())
    place(0, 0, 400, 600, 800)
    let channel = Channel(ends[1])
    channel.say(0, 0, 0, ["internet": internet])
    body(channel, view)
    stop()
    close(ends[1])
}

func load(_ channel: Channel, _ html: String, page: Int = 1, base: String = "https://aether.test/") {
    channel.say(4, page, 0, ["data": Data(html.utf8).base64EncodedString(), "mime": "text/html",
                             "charset": "UTF-8", "base": base])
}

func evaluate(_ channel: Channel, _ script: String, page: Int = 1) -> String {
    channel.say(6, page, 99, ["script": script])
    return channel.wait(69, page)?["value"] as? String ?? "no answer"
}

func open(_ channel: Channel, page: Int = 1, client: Bool = false) {
    channel.say(1, page, 0, ["density": 2.0, "agent": "Aether Test"])
    channel.say(7, page, 0, ["name": "JavaScriptEnabled", "value": true])
    channel.say(7, page, 0, ["name": "Client", "value": client])
}

let script = "<title>Página</title><h1 id=t>Olá, é um teste</h1><input id=i autofocus>"

session(true) { channel, view in
    open(channel, client: true)
    channel.say(8, 1, 0, ["app": ["echo", "add", "fail", "nothing"]])
    channel.say(3, 1, 0, ["shown": true, "x": 0, "y": 100, "width": 800, "height": 1000,
                          "left": 0, "top": 0, "right": 800, "bottom": 1000])
    load(channel, script + String(repeating: "<p>texto</p>", count: 20000))
    check("page starts", channel.wait(64) != nil)
    check("page finishes", channel.wait(66)?["url"] as? String == "https://aether.test/")
    let state = channel.wait(67) { $0["title"] as? String == "Página" && ($0["height"] as? Int ?? 0) > 0 }
    check("title and height arrive", (state?["height"] as? Int ?? 0) > 1000, state)
    check("text", evaluate(channel, "t.textContent") == "\"Olá, é um teste\"")
    check("agent", evaluate(channel, "navigator.userAgent") == "\"Aether Test\"")
    check("no value is null", evaluate(channel, "undefined") == "null")
    check("a script that fails is null", evaluate(channel, "throw 1") == "null")
    check("bridge text", evaluate(channel, "app.echo('é \\u{1F600} \"x\"')") == "\"é 😀 \\\"x\\\"\"")
    check("bridge number and boolean", evaluate(channel, "[app.add(2, 0.5), app.echo(true)]") == "[2.5,true]")
    check("bridge without value", evaluate(channel, "typeof app.nothing()") == "\"undefined\"")
    check("bridge failure is an Error",
          evaluate(channel, "try { app.fail() } catch (e) { e.message }").contains("Java exception"))
    check("a method that is not lent is not there", evaluate(channel, "typeof app.getClass") == "\"undefined\"")
    check("a long message in pieces", {
        let text = String(repeating: "é", count: 200_000)
        channel.say(6, 1, 98, ["script": "'\(text)'.length + app.echo('\(text)')"], pieces: 7)
        let value = channel.wait(69)?["value"] as? String
        return value == "\"200000\(text)\""
    }())

    let clip = view.subviews.first?.subviews.first
    check("place in points", clip?.frame == NSRect(x: 0, y: 50, width: 400, height: 500), clip?.frame)
    check("page width in dp", evaluate(channel, "innerWidth") == "400")
    // Two windows of the app in front, one over part of the other.
    let area: [String: Any] = ["shown": true, "x": 0, "y": 100, "width": 800, "height": 1000,
                               "left": 0, "top": 0, "right": 800, "bottom": 1000]
    let hit = { (x: CGFloat, y: CGFloat) -> Bool in
        // Of the page, or left for the app.
        guard let clip, let root = clip.superview else { return false }
        return root.superview?.hitTest(root.convert(NSPoint(x: x, y: y), to: root.superview?.superview))?.isDescendant(of: clip) == true
    }
    check("a click is of the page", hit(200, 300))
    channel.say(3, 1, 0, area.merging(["over": [[300, 500, 500, 700], [400, 600, 600, 800]], "dim": 0.5, "modal": false]) { $1 })
    _ = evaluate(channel, "0")
    check("a click in a window in front is of the app", !hit(200, 300) && !hit(225, 325) && !hit(275, 375))
    check("and beside it of the page", hit(100, 300) && hit(275, 275))
    let mask = clip?.layer?.mask as? CAShapeLayer
    check("the page opens there, also where the two meet",
          mask?.path?.contains(CGPoint(x: 100, y: 250)) == true && mask?.path?.contains(CGPoint(x: 200, y: 250)) == false
              && mask?.path?.contains(CGPoint(x: 225, y: 275)) == false)
    channel.say(3, 1, 0, area.merging(["over": [[300, 500, 500, 700]], "dim": 0.5, "modal": true]) { $1 })
    _ = evaluate(channel, "0")
    check("a dialog takes every click", !hit(100, 300))
    channel.say(3, 1, 0, area)
    _ = evaluate(channel, "0")
    check("and gives them back", hit(200, 300) && clip?.layer?.mask == nil)
    channel.say(3, 1, 0, ["shown": true, "x": 0, "y": -200, "width": 600, "height": 1000,
                          "left": 0, "top": 200, "right": 600, "bottom": 1000])
    check("another width", { _ = evaluate(channel, "0"); return evaluate(channel, "innerWidth") == "300" }())
    check("a cut page keeps to its part", clip?.frame == NSRect(x: 0, y: 0, width: 300, height: 400), clip?.frame)
    channel.say(3, 1, 0, ["shown": false])
    _ = evaluate(channel, "0")
    check("a hidden page is not shown", clip?.isHidden == true)

    _ = evaluate(channel, "history.pushState(0, '', '/two')")
    check("history", channel.wait(67) { $0["index"] as? Int == 1 } != nil)
    channel.say(9, 1, 0, ["steps": -1])
    check("back", channel.wait(67) { $0["index"] as? Int == 0 && ($0["history"] as? [Any])?.count == 2 } != nil)
    _ = evaluate(channel, "setTimeout(() => location.href = 'https://aether.test/after', 0)")
    let after = channel.wait(71)
    check("the app is asked after it went back", after?["url"] as? String == "https://aether.test/after", after)
    channel.say(13, 1, after?["request"] as? Int ?? 0, ["override": true])
    channel.heard = []
    _ = evaluate(channel, "location.hash = 'close'")
    check("a new fragment finishes again",
          channel.wait(66)?["url"] as? String == "https://aether.test/#close")

    _ = evaluate(channel, "setTimeout(() => location.href = 'https://aether.test/go', 0)")
    let asked = channel.wait(71)
    check("the app is asked", asked?["url"] as? String == "https://aether.test/go" && asked?["main"] as? Bool == true, asked)
    channel.say(13, 1, asked?["request"] as? Int ?? 0, ["override": true])
    let kept = evaluate(channel, "location.href")
    check("and keeps the page", kept == "\"https://aether.test/#close\"", kept)
    _ = evaluate(channel, "setTimeout(() => location.href = 'intent://x', 0)")
    let scheme = channel.wait(71)
    channel.say(13, 1, scheme?["request"] as? Int ?? 0, ["override": false])
    check("a scheme of nobody fails", channel.wait(68)?["code"] as? Int == -10)

    channel.say(4, 1, 0, ["url": "file:///etc/hosts", "headers": [:]])
    check("a file is refused", channel.wait(68)?["code"] as? Int == -10)
    load(channel, "<p id=t>base</p>", base: "file:///etc/")
    _ = channel.wait(66)
    let origin = evaluate(channel, "location.href + origin")
    check("a page of a file has no origin of the Mac", !origin.contains("file"), origin)

    channel.say(11, 0, 5, ["url": "https://a.test/x", "value": "k=v; Path=/x; Secure"])
    check("cookie kept", channel.wait(69, 0)?["done"] as? Bool == true)
    func cookie(_ url: String) -> String {
        channel.say(10, 0, 6, ["url": url])
        return channel.wait(69, 0)?["value"] as? String ?? "?"
    }
    check("cookie read", cookie("https://a.test/x/y") == "k=v", cookie("https://a.test/x/y"))
    check("cookie of another host, path or scheme",
          [cookie("https://b.test/x"), cookie("https://a.test/xy"), cookie("http://a.test/x")] == ["", "", ""])
    channel.say(12, 0, 7, ["session": false])
    check("cookies cleared", channel.wait(69, 0)?["done"] as? Bool == true && cookie("https://a.test/x") == "")
    channel.say(11, 0, 5, ["url": "https://a.test/", "value": "left=1"])
    _ = channel.wait(69, 0)

    load(channel, script)
    _ = channel.wait(66)
    _ = evaluate(channel, "setTimeout(() => app.done = confirm('sure?'), 0)")
    let dialog = channel.wait(72)
    check("the app gets the dialog", dialog?["type"] as? String == "confirm" && dialog?["message"] as? String == "sure?", dialog)
    channel.say(13, 1, dialog?["request"] as? Int ?? 0, ["result": true])
    check("and its answer goes back", evaluate(channel, "app.done") == "true")

    let mine = ["127.0.0.1", "0x7f.1", "127.0.0.1.", "[::ffff:127.0.0.1]", "LOCALHOST", "localhost", "0.0.0.0", "[::1]", "2130706433", "a.localhost", "u:p@127.0.0.1"]
    for host in mine {
        channel.say(4, 1, 0, ["url": "http://\(host):\(port)/", "headers": [:]])
        let before = hits
        let failed = channel.wait(68) != nil
        check("this Mac is not there: \(host)", failed && hits == before, hits - before)
    }
    // Each way that a page has to ask for something.
    let here = "127.0.0.1:\(port)"
    for way in ["setTimeout(() => location.href = 'http://\(here)/go', 0)",
                "setTimeout(() => open('http://\(here)/window'), 0)",
                "document.body.innerHTML = '<form method=post action=http://\(here)/></form>'; setTimeout(() => document.forms[0].submit(), 0)",
                "document.head.append(Object.assign(document.createElement('link'), {rel: 'prefetch', href: 'http://\(here)/'}))",
                "new Image().src = 'http://\(here)/image'", "fetch('http://\(here)/').catch(() => 0)",
                "new WebSocket('ws://\(here)/')", "new EventSource('http://\(here)/')",
                "navigator.sendBeacon('http://\(here)/', 'x')",
                "document.body.append(Object.assign(document.createElement('iframe'), {src: 'http://localhost:\(port)/'}))",
                "document.head.append(Object.assign(document.createElement('link'), {rel: 'stylesheet', href: 'http://\(here)/'}))",
                "document.head.append(Object.assign(document.createElement('link'), {rel: 'preconnect', href: 'http://\(here)/'}))",
                "document.head.append(Object.assign(document.createElement('link'), {rel: 'dns-prefetch', href: 'http://\(here)/'}))",
                "new Worker(URL.createObjectURL(new Blob([\"fetch('http://\(here)/')\"])))"] {
        load(channel, script, base: "http://aether.test/")
        _ = channel.wait(66)
        let before = hits
        _ = evaluate(channel, way + "; 0")
        // The app may allow it, and it still goes nowhere.
        if let asked = channel.wait(71, for: 1) {
            channel.say(13, 1, asked["request"] as? Int ?? 0, ["override": false])
            check("allowed by the app and refused", channel.wait(68)?["code"] as? Int == -1)
        }
        check("nothing reaches this Mac: \(way.prefix(60))", hits == before, hits - before)
    }

    open(channel, page: 2)
    channel.say(7, 2, 0, ["name": "JavaScriptEnabled", "value": false])
    load(channel, "<p id=t>a</p><script>t.textContent = 'b'</script>", page: 2)
    _ = channel.wait(66, 2)
    check("no scripts unless asked", evaluate(channel, "document.getElementById('t').textContent", page: 2) == "\"a\"")
    channel.say(2, 2, 0, [:])
    check("a closed page leaves the view", {
        _ = evaluate(channel, "0")
        return view.subviews.first?.subviews.count == 1
    }())
}

session(false) { channel, view in
    open(channel)
    channel.say(10, 0, 6, ["url": "https://a.test/"])
    check("cookies end with the session", channel.wait(69, 0)?["any"] as? Bool == false)
    channel.say(4, 1, 0, ["url": "https://example.com/", "headers": [:]])
    let failed = channel.wait(68)
    check("no INTERNET, no page", failed?["description"] as? String == "net::ERR_ACCESS_DENIED", failed)
    load(channel, script)
    check("a local page works without INTERNET", channel.wait(66) { ($0["url"] as? String ?? "").contains("aether") } != nil)
    check("and it is that page", evaluate(channel, "t.textContent").contains("Olá"))
    let other = evaluate(channel, "typeof RTCPeerConnection + ' ' + typeof WebTransport")
    check("nor another way to the network", other == "\"undefined undefined\"", other)
    _ = evaluate(channel, "document.body.append(document.createElement('iframe')); 0")
    let inner = evaluate(channel, "typeof frames[0].RTCPeerConnection")
    check("not even in a new frame", inner == "\"undefined\"", inner)
    for way in ["new Image().src = 'http://X/'", "fetch('http://X/').catch(() => 0)", "new WebSocket('ws://X/')",
                "document.body.append(Object.assign(document.createElement('iframe'), {src: 'http://X/'}))",
                "setTimeout(() => location.href = 'http://X/', 0)"] {
        // A name that only the rule for no network stops: this one leads here.
        let before = hits
        _ = evaluate(channel, way.replacingOccurrences(of: "X", with: "localtest.me:\(port)") + "; 0")
        _ = channel.wait(1000, for: 1)
        check("no network: \(way.prefix(50))", hits == before, hits - before)
    }
    _ = evaluate(channel, "fetch('https://example.com/').then(() => window.r = 'open', () => window.r = 'shut'); 0")
    _ = channel.wait(1000, for: 2)
    check("fetch is refused", evaluate(channel, "window.r") == "\"shut\"")
}
print(failures == 0 ? "ALL PASS" : "\(failures) FAILED")
exit(failures == 0 ? 0 : 1)
