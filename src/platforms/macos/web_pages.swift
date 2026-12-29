// The pages of an app, drawn by WebKit inside its window (AET-226). This is a
// library of its own: the window opens it with the first message, so an app
// without pages never loads WebKit. The messages and their numbers are those
// of src/subsystems/android/web/mod.rs.
import AppKit
import WebKit

private enum Kind {
    static let hello = 0, open = 1, close = 2, place = 3, load = 4, command = 5, evaluate = 6
    static let setting = 7, objects = 8, move = 9, getCookie = 10, setCookie = 11, clearCookies = 12, answer = 13
    static let pointer = 14, scroll = 15, find = 16
    static let started = 64, committed = 65, finished = 66, state = 67, failed = 68, reply = 69
    static let call = 70, navigate = 71, dialog = 72, httpError = 73, download = 74, scrolled = 76, fetch = 77
}

private typealias Body = [String: Any]

/// Bytes of text in a piece, and in a whole message.
private let pieceLimit = 60_000, messageLimit = 64 << 20

/// Where the pages are, behind the picture of the app. The mouse there goes on
/// to the view of the app, and a click does not take the keyboard from a page.
private final class Frame: NSView {
    override var isFlipped: Bool { true }
    override func hitTest(_ point: NSPoint) -> NSView? {
        let here = convert(point, from: superview)
        return subviews.contains { !$0.isHidden && $0.frame.contains(here) } ? self : nil
    }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { superview?.acceptsFirstMouse(for: event) ?? false }
}

/// The part of a page that the app shows.
private final class Clip: NSView {
    override var isFlipped: Bool { true }
    // What a page leaves unused does not become typing or clicks of the app.
    // Escape does: it is the back key.
    override func keyDown(with event: NSEvent) { if event.keyCode == 53 { super.keyDown(with: event) } }
    override func keyUp(with event: NSEvent) { if event.keyCode == 53 { super.keyUp(with: event) } }
    // Nor does what comes back from it go around again.
    override func mouseDown(with event: NSEvent) {}
    override func mouseDragged(with event: NSEvent) {}
    override func mouseUp(with event: NSEvent) {}
    override func rightMouseDown(with event: NSEvent) {}
    override func rightMouseUp(with event: NSEvent) {}
    override func scrollWheel(with event: NSEvent) {}

    // There is no menu bar item to carry these.
    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        guard event.type == .keyDown, let first = window?.firstResponder as? NSView, first.isDescendant(of: self),
              event.modifierFlags.intersection([.command, .control, .option]) == .command,
              let key = event.charactersIgnoringModifiers?.lowercased() else {
            return super.performKeyEquivalent(with: event)
        }
        let actions = ["c": "copy:", "v": "paste:", "x": "cut:", "a": "selectAll:"]
        if let name = actions[key] { return NSApp.sendAction(Selector(name), to: nil, from: self) }
        return super.performKeyEquivalent(with: event)
    }
}

/// A content controller keeps its handler, which would keep the page.
private final class Ear: NSObject, WKScriptMessageHandler {
    weak var page: Page?
    init(_ page: Page) { self.page = page }
    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
        page?.userContentController(controller, didReceive: message)
    }
}


/// What a page asks for that WebKit does not fetch by itself: the files of the
/// app, and every address once the app wants to answer them
/// (`shouldInterceptRequest`). The app is asked first, then the network.
private final class Courier: NSObject, WKURLSchemeHandler, URLSessionDataDelegate {
    final class Job {
        let number: Int, task: WKURLSchemeTask, main: Bool
        var request: URLRequest
        var transfer: URLSessionDataTask?
        /// A fetch can own an app stream before its first reply reaches the
        /// window. Keep its pending callback through the gap between pieces.
        var question: Int?
        /// Text of the app, whole before the addresses in it are changed.
        var text: Data?
        init(_ number: Int, _ task: WKURLSchemeTask) {
            (self.number, self.task, request) = (number, task, task.request)
            main = request.url == request.mainDocumentURL
                && request.value(forHTTPHeaderField: "Accept")?.hasPrefix("text/html") == true
        }
    }
    unowned let page: Page
    private var jobs: [Int: Job] = [:]
    private var last = 0
    private lazy var session: URLSession = {
        let setup = URLSessionConfiguration.ephemeral
        // The cookies are those of the pages.
        setup.httpCookieStorage = nil
        setup.httpShouldSetCookies = false
        return URLSession(configuration: setup, delegate: self, delegateQueue: .main)
    }()

    init(_ page: Page) { self.page = page }

    private func alive(_ job: Job) -> Bool { jobs[job.number] === job }

    func webView(_ web: WKWebView, start task: WKURLSchemeTask) {
        last += 1
        let job = Job(last, task)
        jobs[last] = job
        guard let url = job.request.url else { return fail(job, NSURLErrorBadURL) }
        let own = Pages.isFile(url)
        // Only a page that the app wrote or has in its files gets the others.
        guard !own || page.files else { return fail(job, NSURLErrorNoPermissionsToReadFile) }
        let device = Pages.device(url)
        var question: Body = [
            "id": job.number, "url": Pages.outward(url.absoluteString), "method": job.request.httpMethod ?? "GET",
            "main": job.main, "headers": job.request.allHTTPHeaderFields ?? [:], "device": device,
        ]
        if device, let body = job.request.httpBody { question["post"] = body.base64EncodedString() }
        job.question = page.ask(Kind.fetch, question) { [weak self] answer in
            guard let self, self.alive(job) else { return }
            guard let answer else { return self.fail(job, NSURLErrorCancelled) }
            if answer["network"] as? Bool == true {
                job.question = nil
                return own ? self.fail(job, NSURLErrorFileDoesNotExist) : self.go(job)
            }
            if let error = answer["error"] as? Int {
                job.question = nil
                return self.fail(job, error)
            }
            self.head(job, url, answer, own)
        }
    }

    func webView(_ web: WKWebView, stop task: WKURLSchemeTask) {
        for job in jobs.values where job.task === task { drop(job) }
    }

    func end() {
        for job in jobs.values { drop(job) }
        session.invalidateAndCancel()
    }

    private func drop(_ job: Job) {
        jobs[job.number] = nil
        job.transfer?.cancel()
        if let question = job.question { page.cancelFetch(question, job.number) }
    }

    private func fail(_ job: Job, _ code: Int) {
        guard alive(job) else { return }
        let url = job.request.url
        drop(job)
        job.task.didFailWithError(NSError(domain: NSURLErrorDomain, code: code,
                                          userInfo: url.map { [NSURLErrorFailingURLErrorKey: $0] } ?? [:]))
    }

    // From the app.

    private func head(_ job: Job, _ url: URL, _ answer: Body, _ own: Bool) {
        var fields: [String: String] = [:]
        for (name, value) in answer["headers"] as? [String: String] ?? [:]
        where !["content-type", "content-length", "content-encoding"].contains(name.lowercased()) {
            fields[name] = value
        }
        let mime = answer["mime"] as? String ?? "", charset = answer["charset"] as? String ?? ""
        if !mime.isEmpty { fields["Content-Type"] = charset.isEmpty ? mime : "\(mime); charset=\(charset)" }
        // The fonts of the app are asked as from another site.
        if own, url.path.hasPrefix("/android_") { fields["Access-Control-Allow-Origin"] = "*" }
        guard let response = HTTPURLResponse(url: url, statusCode: answer["status"] as? Int ?? 200,
                                             httpVersion: "HTTP/1.1", headerFields: fields) else {
            return fail(job, NSURLErrorBadServerResponse)
        }
        let kinds = ["html", "javascript", "css", "svg"]
        if page.files, kinds.contains(where: mime.lowercased().contains) { job.text = Data() }
        job.task.didReceive(response)
        if alive(job) { next(job) }
    }

    private func next(_ job: Job) {
        job.question = page.ask(Kind.fetch, ["id": job.number, "next": true]) { [weak self] answer in
            guard let self, self.alive(job) else { return }
            guard let answer, let data = Data(base64Encoded: answer["data"] as? String ?? "") else {
                return self.fail(job, NSURLErrorNetworkConnectionLost)
            }
            if job.text != nil { job.text?.append(data) } else if !data.isEmpty { job.task.didReceive(data) }
            guard self.alive(job) else { return }
            if answer["end"] as? Bool != true { return self.next(job) }
            if let text = job.text { job.task.didReceive(Pages.inward(text)) }
            guard self.alive(job) else { return }
            self.jobs[job.number] = nil
            job.task.didFinish()
        }
    }

    // From the network.

    private func go(_ job: Job) {
        guard let url = job.request.url, page.connects(url) else { return fail(job, NSURLErrorNoPermissionsToReadFile) }
        guard asksFirst(job.request) else { return send(job) }
        // WebKit leaves this question to who fetches.
        var question = URLRequest(url: url)
        question.httpMethod = "OPTIONS"
        let named = custom(job.request)
        for name in ["Origin", "Referer", "User-Agent"] {
            question.setValue(job.request.value(forHTTPHeaderField: name), forHTTPHeaderField: name)
        }
        question.setValue(job.request.httpMethod, forHTTPHeaderField: "Access-Control-Request-Method")
        if !named.isEmpty {
            question.setValue(named.joined(separator: ","), forHTTPHeaderField: "Access-Control-Request-Headers")
        }
        session.dataTask(with: question) { [weak self] _, response, _ in
            guard let self, self.alive(job) else { return }
            func list(_ name: String) -> [String] {
                ((response as? HTTPURLResponse)?.value(forHTTPHeaderField: name) ?? "").lowercased()
                    .split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }
            }
            let method = (job.request.httpMethod ?? "GET").lowercased()
            let origin = job.request.value(forHTTPHeaderField: "Origin")?.lowercased() ?? ""
            let methods = list("Access-Control-Allow-Methods"), headers = list("Access-Control-Allow-Headers")
            let status = (response as? HTTPURLResponse)?.statusCode ?? 0
            let good = (200..<300).contains(status)
                && list("Access-Control-Allow-Origin").contains { $0 == "*" || $0 == origin }
                && (["get", "head", "post"].contains(method) || methods.contains(method) || methods.contains("*"))
                && named.allSatisfy { headers.contains($0) || headers.contains("*") && $0 != "authorization" }
            if good { self.send(job) } else { self.fail(job, NSURLErrorNoPermissionsToReadFile) }
        }.resume()
    }

    private func custom(_ request: URLRequest) -> [String] {
        let plain = ["accept", "accept-language", "content-language", "user-agent", "origin", "referer", "cookie",
                     "cache-control", "pragma", "content-length", "priority", "range"]
        let forms = ["application/x-www-form-urlencoded", "multipart/form-data", "text/plain"]
        return (request.allHTTPHeaderFields ?? [:]).compactMap { name, value in
            let name = name.lowercased()
            if plain.contains(name) || name.hasPrefix("sec-") { return nil }
            if name == "content-type", forms.contains(where: value.lowercased().hasPrefix) { return nil }
            return name
        }.sorted()
    }

    private func asksFirst(_ request: URLRequest) -> Bool {
        let site = request.value(forHTTPHeaderField: "Sec-Fetch-Site")
        guard request.value(forHTTPHeaderField: "Sec-Fetch-Mode") == "cors", site != "same-origin" else { return false }
        return !["GET", "HEAD", "POST"].contains(request.httpMethod ?? "GET") || !custom(request).isEmpty
    }

    private func send(_ job: Job) {
        cookies(job, job.request) { [weak self] request in
            guard let self, self.alive(job) else { return }
            let transfer = self.session.dataTask(with: request)
            transfer.taskDescription = String(job.number)
            job.transfer = transfer
            transfer.resume()
        }
    }

    /// The cookies of the address. One of another site than the page gets none.
    private func cookies(_ job: Job, _ request: URLRequest, _ done: @escaping (URLRequest) -> Void) {
        guard let url = request.url else { return done(request) }
        let top = job.main ? nil : request.mainDocumentURL?.host?.lowercased()
        page.pages.store.httpCookieStore.getAllCookies { all in
            let good = all.filter { cookie in
                guard Pages.goes(cookie, to: url) else { return false }
                guard !job.main else { return true }
                let domain = cookie.domain.lowercased().drop { $0 == "." }
                return top.map { $0 == domain || $0.hasSuffix(".\(domain)") || domain.hasSuffix(".\($0)") } ?? false
            }
            var ready = request
            let text = good.sorted { $0.path.count > $1.path.count }.map { $0.name + "=" + $0.value }
            ready.setValue(text.isEmpty ? nil : text.joined(separator: "; "), forHTTPHeaderField: "Cookie")
            done(ready)
        }
    }

    private func keep(_ response: HTTPURLResponse, _ job: Job, _ done: @escaping () -> Void) {
        guard let url = response.url, let fields = response.allHeaderFields as? [String: String] else { return done() }
        let top = job.request.mainDocumentURL?.host?.lowercased() ?? ""
        let left = DispatchGroup()
        for cookie in HTTPCookie.cookies(withResponseHeaderFields: fields, for: url) {
            let domain = cookie.domain.lowercased().drop { $0 == "." }
            guard job.main || top == domain || top.hasSuffix(".\(domain)") || domain.hasSuffix(".\(top)") else { continue }
            left.enter()
            page.pages.store.httpCookieStore.setCookie(cookie) { left.leave() }
        }
        left.notify(queue: .main, execute: done)
    }

    private func job(_ task: URLSessionTask) -> Job? { task.taskDescription.flatMap(Int.init).flatMap { jobs[$0] } }

    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
        guard let job = job(task), let to = newRequest.url else { return completionHandler(nil) }
        let stop = { [self] (code: Int) in
            completionHandler(nil)
            fail(job, code)
        }
        guard page.connects(to), !Pages.device(to) else { return stop(NSURLErrorNoPermissionsToReadFile) }
        keep(response, job) { [self] in
            guard alive(job) else { return completionHandler(nil) }
            page.follows(to, newRequest.httpMethod ?? "GET", job.main) { [self] good in
                guard alive(job) else { return completionHandler(nil) }
                // As for any other page that the app refuses.
                guard good else { return stop(NSURLErrorCancelled) }
                var next = newRequest
                next.mainDocumentURL = job.main ? to : job.request.mainDocumentURL
                job.request = next
                let told = NSSelectorFromString("_didPerformRedirection:newRequest:")
                let task = job.task as AnyObject
                if task.responds(to: told) { _ = task.perform(told, with: response, with: next as NSURLRequest) }
                cookies(job, next) { [self] in completionHandler(alive(job) ? $0 : nil) }
            }
        }
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
                    completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        guard let job = job(dataTask), let http = response as? HTTPURLResponse else { return completionHandler(.cancel) }
        keep(http, job) { [self] in
            guard alive(job) else { return completionHandler(.cancel) }
            job.task.didReceive(http)
            completionHandler(alive(job) ? .allow : .cancel)
        }
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        job(dataTask)?.task.didReceive(data)
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        guard let job = job(task) else { return }
        jobs[job.number] = nil
        if let error { job.task.didFailWithError(error) } else { job.task.didFinish() }
    }
}

private final class Page: NSObject, WKNavigationDelegate, WKUIDelegate {
    /// Scripts of Aether, out of sight of those of the page.
    private static let world = WKContentWorld.world(name: "aether")
    private static let watch = """
        (() => {
          let last = "";
          const say = () => {
            const root = document.scrollingElement || document.documentElement;
            if (!root) return;
            const now = [scrollX, scrollY, root.scrollWidth, root.scrollHeight];
            if (String(now) === last) return;
            last = String(now);
            webkit.messageHandlers.aether.postMessage(now);
          };
          document.addEventListener("scroll", say, { passive: true });
          addEventListener("load", say);
          document.addEventListener("DOMContentLoaded", () => {
            const sizes = new ResizeObserver(say);
            sizes.observe(document.documentElement);
            if (document.body) sizes.observe(document.body);
            say();
          });
        })();
        """
    /// The text of a page that names no font has no serifs on Android. Any rule
    /// of the page is stronger, and its document stays as it is.
    private static let letters = """
        (() => {
          const sheet = new CSSStyleSheet();
          sheet.replaceSync(":where(html){font-family:sans-serif}");
          document.adoptedStyleSheets = [sheet, ...document.adoptedStyleSheets];
        })();
        """
    /// Marks what the app searches without a change to the document, and
    /// answers which mark is the current one and how many there are.
    private static let search = #"""
        ask => {
          const state = globalThis.aetherFound ??= { ranges: [], at: 0 };
          const names = ["aether-found", "aether-current"];
          if (ask.clear || ask.text !== undefined) {
            state.ranges = [];
            state.at = 0;
            names.forEach(name => CSS.highlights.delete(name));
          }
          if (ask.text) {
            if (!state.styled) {
              const sheet = new CSSStyleSheet();
              sheet.replaceSync("::highlight(aether-found) { background-color: #ffff00; color: #000 }" +
                "::highlight(aether-current) { background-color: #ff9632; color: #000 }");
              document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
              state.styled = true;
            }
            const blocks = new Map();
            const block = at => {
              if (!at.parentElement || !/^(inline$|contents$|ruby)/.test(getComputedStyle(at).display)) return at;
              if (!blocks.has(at)) blocks.set(at, block(at.parentElement));
              return blocks.get(at);
            };
            // Words may go from one element to the next, not from block to block.
            const walk = document.createTreeWalker(document.body || document.documentElement, NodeFilter.SHOW_TEXT);
            const nodes = [], texts = [];
            let length = 0, last = null;
            while (walk.nextNode()) {
              const node = walk.currentNode, parent = node.parentElement;
              if (!parent || !node.length || !parent.checkVisibility({ visibilityProperty: true })) continue;
              const now = block(parent);
              if (last && now !== last) { texts.push("\uFFFF"); length += 1; }
              last = now;
              nodes.push([length, node]);
              texts.push(node.data);
              length += node.length;
            }
            const plain = ask.text.replace(/[.*+?^${}()|[\]\\\/]/g, "\\$&").replace(/\s+/g, "\\s+");
            let at = 0;
            const place = (offset, end) => {
              while (at + 1 < nodes.length && nodes[at + 1][0] < offset + (end ? 0 : 1)) at += 1;
              return [nodes[at][1], offset - nodes[at][0]];
            };
            for (const match of texts.join("").matchAll(new RegExp(plain, "giu"))) {
              const range = document.createRange();
              range.setStart(...place(match.index, false));
              range.setEnd(...place(match.index + match[0].length, true));
              state.ranges.push(range);
            }
            const all = new Highlight();
            state.ranges.forEach(range => all.add(range));
            CSS.highlights.set(names[0], all);
            const seen = state.ranges.findIndex(range => range.getBoundingClientRect().bottom >= 0);
            state.at = Math.max(seen, 0);
          }
          const total = state.ranges.length;
          if (ask.forward !== undefined && total) state.at = (state.at + (ask.forward ? 1 : total - 1)) % total;
          if (total) {
            const range = state.ranges[state.at], box = range.getBoundingClientRect();
            const current = new Highlight(range);
            current.priority = 1;
            CSS.highlights.set(names[1], current);
            if (box.top < 0 || box.bottom > innerHeight || box.left < 0 || box.right > innerWidth) {
              range.startContainer.parentElement.scrollIntoView({ block: "center", inline: "nearest", behavior: "instant" });
            }
          }
          return [state.at, total];
        }
        """#
    fileprivate unowned let pages: Pages
    private let number: Int
    private let density: CGFloat
    private var agent: String
    private var web: WKWebView?
    private let clip = Clip()
    /// The keyboard was in the page when the app took it.
    private var typing = false
    private var place: Body = ["shown": false]
    private var settings: Body = [:]
    private var objects: [String: [String]] = [:]
    private let secret = UUID().uuidString
    private var observations: [NSKeyValueObservation] = []
    private var told = false
    /// The app asked for this navigation, so it is not asked about it.
    private var own = false
    /// The app wrote the page itself, and its address is only a name.
    private var written = false
    private var provisional = false
    /// The page is of the app, which may show its own files in it.
    private(set) var files = false
    private lazy var courier = Courier(self)
    /// Every address goes through the courier.
    private var catches = false
    private var address: URL?
    private var height = 0
    private var forgotten: WKBackForwardListItem?
    private var lastRequest = 0
    private var waiting: [Int: (Body?) -> Void] = [:]

    init(_ pages: Pages, _ number: Int, _ body: Body) {
        self.pages = pages
        self.number = number
        density = max(0.5, body["density"] as? CGFloat ?? 1)
        agent = body["agent"] as? String ?? ""
        super.init()
        clip.wantsLayer = true
        clip.layer?.masksToBounds = true
        clip.isHidden = true
        clip.layer?.backgroundColor = .white
        pages.root.addSubview(clip)
    }

    /// Made with the first page, when the app has already said how it wants it.
    private func view(_ first: URL? = nil) -> WKWebView {
        if let web { return web }
        let setup = WKWebViewConfiguration()
        // The address of the device is the app itself, not this Mac.
        catches = settings["Intercept"] as? Bool == true || first.map(Pages.device) == true
        for scheme in Pages.files { setup.setURLSchemeHandler(courier, forURLScheme: scheme) }
        if catches { Pages.catching { setup.setURLSchemeHandler(courier, forURLScheme: $0) } }
        setup.websiteDataStore = pages.store
        setup.preferences.javaScriptCanOpenWindowsAutomatically =
            settings["JavaScriptCanOpenWindowsAutomatically"] as? Bool ?? false
        setup.mediaTypesRequiringUserActionForPlayback =
            settings["MediaPlaybackRequiresUserGesture"] as? Bool ?? true ? .all : []
        let made = WKWebView(frame: CGRect(x: 0, y: 0, width: 412, height: 800), configuration: setup)
        made.navigationDelegate = self
        made.uiDelegate = self
        made.customUserAgent = agent
        // What it leaves clear shows the background that the app gave it.
        made.setValue(false, forKey: "drawsBackground")
        clip.addSubview(made)
        web = made
        setup.userContentController.add(Ear(self), contentWorld: Page.world, name: "aether")
        for rules in catches ? pages.sockets : pages.rules { setup.userContentController.add(rules) }
        block()
        scripts()
        observations = [
            made.observe(\.estimatedProgress) { [weak self] _, _ in self?.changed() },
            made.observe(\.title) { [weak self] _, _ in self?.changed() },
            made.observe(\.canGoBack) { [weak self] _, _ in self?.changed() },
            made.observe(\.canGoForward) { [weak self] _, _ in self?.changed() },
            made.observe(\.url) { [weak self] view, _ in self?.moved(view.url) },
        ]
        layout()
        return made
    }

    private func block() {
        // The courier looks at the setting for each address.
        guard let web, !catches, let rules = pages.offline, settings["BlockNetworkLoads"] as? Bool == true else { return }
        web.configuration.userContentController.add(rules)
    }

    /// Whether the network may be asked for this address.
    func connects(_ url: URL) -> Bool { pages.reaches(url) && settings["BlockNetworkLoads"] as? Bool != true }

    private func reaches(_ url: URL) -> Bool { catches || pages.reaches(url) }

    /// A page that the network sends elsewhere: the app says whether it goes.
    func follows(_ url: URL, _ method: String, _ main: Bool, _ done: @escaping (Bool) -> Void) {
        guard main, settings["Client"] as? Bool == true, method != "POST" else { return done(true) }
        ask(Kind.navigate, ["url": url.absoluteString, "method": method, "main": true, "redirect": true,
                            "gesture": false]) { done(!($0?["override"] as? Bool ?? true)) }
    }

    private func scripts() {
        guard let content = web?.configuration.userContentController else { return }
        content.removeAllUserScripts()
        func add(_ source: String) {
            content.addUserScript(WKUserScript(source: source, injectionTime: .atDocumentStart, forMainFrameOnly: false))
        }
        content.addUserScript(WKUserScript(source: Page.watch, injectionTime: .atDocumentStart, forMainFrameOnly: true,
                                           in: Page.world))
        content.addUserScript(WKUserScript(source: Page.letters, injectionTime: .atDocumentStart,
                                           forMainFrameOnly: false, in: Page.world))
        if !pages.internet {
            // Not a request, so the rules do not see it.
            add("for(const n of ['RTCPeerConnection','webkitRTCPeerConnection','WebTransport'])" +
                "Object.defineProperty(window,n,{value:undefined,writable:false,configurable:false});")
        }
        guard !objects.isEmpty, let names = Pages.json(objects), let key = Pages.json(secret) else { return }
        // A prompt is the only question that WebKit answers before the next
        // statement, as an object of Java does.
        add("""
        (() => {
          const ask = window.prompt.bind(window), key = \(key), objects = \(names);
          const parse = JSON.parse, write = JSON.stringify, Failure = Error;
          for (const object of Object.keys(objects)) {
            const lent = {};
            for (const method of objects[object]) {
              lent[method] = (...given) => {
                const answer = parse(ask(key, write({object, method, arguments: given})) || '{"error":"gone"}');
                if (answer.error !== undefined) throw new Failure(answer.error);
                return answer.value;
              };
            }
            window[object] = lent;
          }
        })();
        """)
    }

    func layout() {
        let scale = pages.scale
        let number = { (name: String) -> CGFloat in self.place[name] as? CGFloat ?? 0 }
        let shown = place["shown"] as? Bool == true && scale > 0
        clip.isHidden = !shown
        guard shown else {
            // A field of a page that is gone keeps no keyboard.
            if let window = clip.window, let first = window.firstResponder as? NSView, first.isDescendant(of: clip) {
                window.makeFirstResponder(pages.root.superview)
            }
            return
        }
        let left = number("left") * scale, top = number("top") * scale
        clip.frame = CGRect(x: number("x") * scale + left, y: number("y") * scale + top,
                            width: number("right") * scale - left, height: number("bottom") * scale - top)
        focus()
        guard let web else { return }
        web.frame = CGRect(x: -left, y: -top, width: number("width") * scale, height: number("height") * scale)
        let zoom = scale * density * CGFloat(settings["TextZoom"] as? Int ?? 100) / 100
        if abs(web.pageZoom - zoom) > 0.001 { web.pageZoom = zoom }
    }

    /// A dialog of the app takes the keyboard from the page and gives it back.
    private func focus() {
        guard let window = clip.window, let first = window.firstResponder as? NSView else { return }
        if place["focused"] as? Bool ?? true {
            if typing, first === pages.root.superview { window.makeFirstResponder(web) }
            typing = false
        } else if first.isDescendant(of: clip) {
            typing = true
            window.makeFirstResponder(pages.root.superview)
        }
    }

    // The pointer. The app sees each event first, and says which are of the page.

    func holds(_ point: CGPoint) -> Bool { !clip.isHidden && clip.frame.contains(point) }

    func give(_ event: NSEvent) {
        guard let web else { return }
        switch event.type {
        case .leftMouseDown:
            typing = false
            if let first = web.window?.firstResponder as? NSView, !first.isDescendant(of: web) {
                web.window?.makeFirstResponder(web)
            }
            web.mouseDown(with: event)
        case .leftMouseDragged: web.mouseDragged(with: event)
        case .leftMouseUp: web.mouseUp(with: event)
        case .rightMouseDown: web.rightMouseDown(with: event)
        case .rightMouseUp: web.rightMouseUp(with: event)
        case .scrollWheel: web.scrollWheel(with: event)
        default: break
        }
    }

    /// The app took the gesture back: the button goes up outside of the page.
    func drop(_ event: NSEvent) {
        guard let web, let up = NSEvent.mouseEvent(
            with: .leftMouseUp, location: NSPoint(x: -10000, y: -10000), modifierFlags: [], timestamp: event.timestamp,
            windowNumber: event.windowNumber, context: nil, eventNumber: event.eventNumber, clickCount: 0,
            pressure: 0) else { return }
        web.mouseUp(with: up)
    }

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
        guard message.webView === web, let now = message.body as? [NSNumber], now.count == 4 else { return }
        height = now[3].intValue
        tell(Kind.scrolled, ["x": now[0], "y": now[1], "width": now[2], "height": now[3]])
    }

    /// The part of the page on the screen, for a picture of the window.
    func picture(_ done: @escaping (CGImage?, CGRect) -> Void) {
        guard let web, !clip.isHidden else { return done(nil, .zero) }
        let part = WKSnapshotConfiguration()
        part.rect = clip.bounds.offsetBy(dx: -web.frame.minX, dy: -web.frame.minY)
        let place = clip.frame, behind = clip.layer?.backgroundColor
        web.takeSnapshot(with: part) { image, _ in
            guard let page = image?.cgImage(forProposedRect: nil, context: nil, hints: nil),
                  let all = CGContext(data: nil, width: page.width, height: page.height, bitsPerComponent: 8,
                                      bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            else { return done(nil, place) }
            let whole = CGRect(x: 0, y: 0, width: page.width, height: page.height)
            if let behind {
                all.setFillColor(behind)
                all.fill(whole)
            }
            all.draw(page, in: whole)
            done(all.makeImage(), place)
        }
    }

    /// Script completion precedes rendering. Request one point after pending
    /// screen updates and discard the image. Each callback acknowledges only
    /// the request that started it, never a later change to the same view.
    private func visualState(_ request: Int) {
        guard request != 0 else { return }
        let current = view()
        let part = WKSnapshotConfiguration()
        part.afterScreenUpdates = true
        part.rect = CGRect(x: 0, y: 0, width: 1, height: 1)
        current.takeSnapshot(with: part) { [weak self, weak current] image, error in
            guard let self, let current, self.web === current else { return }
            self.pages.send(Kind.reply, self.number, request, ["ready": image != nil && error == nil])
        }
    }

    func receive(_ kind: Int, _ request: Int, _ body: Body) {
        switch kind {
        case Kind.place:
            place = body
            layout()
        case Kind.load: load(body)
        case Kind.command:
            let name = body["name"] as? String ?? ""
            if name == "visualState" { visualState(request) }
            else { command(name) }
        case Kind.evaluate:
            view().evaluateJavaScript(Pages.inward(body["script"] as? String ?? "")) { [weak self] value, _ in
                guard request != 0, let self else { return }
                let text = Pages.outward(value.flatMap(Pages.json) ?? "null")
                self.pages.send(Kind.reply, self.number, request, ["value": text])
            }
        case Kind.setting:
            guard let name = body["name"] as? String else { return }
            settings[name] = body["value"]
            if name == "UserAgentString", let text = body["value"] as? String {
                agent = text
                web?.customUserAgent = text
            }
            if name == "BlockNetworkLoads" { block() }
            if name == "TextZoom" { layout() }
            if name == "Background", let rgb = body["value"] as? Int {
                let part = { (shift: Int) in CGFloat((rgb >> shift) & 255) / 255 }
                clip.layer?.backgroundColor = CGColor(srgbRed: part(16), green: part(8), blue: part(0), alpha: 1)
            }
        case Kind.objects:
            objects = body as? [String: [String]] ?? [:]
            scripts()
        case Kind.move:
            guard let web, let item = web.backForwardList.item(at: body["steps"] as? Int ?? 0) else { return }
            web.go(to: item)
        case Kind.scroll:
            guard let x = body["x"] as? Double, let y = body["y"] as? Double, x.isFinite, y.isFinite else { return }
            web?.evaluateJavaScript("scrollTo({left:\(x),top:\(y),behavior:'instant'})", in: nil, in: Page.world)
        case Kind.find:
            let answer = { [weak self] (found: [Int]) in
                guard request != 0, let self else { return }
                self.pages.send(Kind.reply, self.number, request, ["active": found[0], "total": found[1]])
            }
            guard let web, let ask = Pages.json(body) else { return answer([0, 0]) }
            web.evaluateJavaScript("(\(Page.search))(\(ask))", in: nil, in: Page.world) { result in
                let found = (try? result.get()) as? [NSNumber] ?? []
                if found.count != 2 { print("web: search failed") }
                answer(found.count == 2 ? found.map(\.intValue) : [0, 0])
            }
        case Kind.answer: waiting.removeValue(forKey: request)?(body)
        default: print("web: message \(kind) ignored")
        }
    }

    private func load(_ body: Body) {
        if let encoded = body["data"] as? String, let data = Data(base64Encoded: encoded) {
            let named = Pages.inward(body["base"] as? String ?? "about:blank")
            let base = URL(string: named) ?? URL(string: "about:blank")!
            let web = view(base)
            files = true
            own = true
            written = true
            let mime = body["mime"] as? String ?? "text/html", charset = body["charset"] as? String ?? "UTF-8"
            if base.scheme == "http" || base.scheme == "https" {
                // Only this one gets a place in the history, as on Android.
                web.loadSimulatedRequest(URLRequest(url: base), response: URLResponse(
                    url: base, mimeType: mime, expectedContentLength: data.count, textEncodingName: charset),
                    responseData: Pages.inward(data))
            } else {
                web.load(Pages.inward(data), mimeType: mime, characterEncodingName: charset, baseURL: base)
            }
            return
        }
        let text = body["url"] as? String ?? ""
        guard let url = URL(string: Pages.inward(text)), Pages.shows(url) || Pages.isFile(url) else {
            refuse(text)
            return
        }
        let web = view(url)
        guard reaches(url) else { return deny(text) }
        var question = URLRequest(url: url)
        for (name, value) in body["headers"] as? [String: String] ?? [:] {
            question.setValue(value, forHTTPHeaderField: name)
        }
        if let post = body["post"] as? String {
            question.httpMethod = "POST"
            question.httpBody = Data(base64Encoded: post)
        }
        own = true
        web.load(question)
    }

    private func deny(_ url: String) {
        tell(Kind.failed, ["url": url, "code": -1, "description": "net::ERR_ACCESS_DENIED", "main": true])
        tell(Kind.finished, ["url": url])
    }

    private func refuse(_ url: String) {
        tell(Kind.failed, ["url": url, "code": -10, "description": "net::ERR_UNKNOWN_URL_SCHEME", "main": true])
        tell(Kind.finished, ["url": url])
    }

    private func command(_ name: String) {
        guard let web else { return }
        switch name {
        case "stop": web.stopLoading()
        case "reload": web.reload()
        case "clearHistory":
            // WebKit keeps it. The app no longer sees it or goes back in it.
            forgotten = web.backForwardList.currentItem
            changed()
        case "clearCache":
            let caches: Set = [WKWebsiteDataTypeMemoryCache, WKWebsiteDataTypeDiskCache]
            pages.store.removeData(ofTypes: caches, modifiedSince: .distantPast) {}
        default: print("web: command \(name) ignored")
        }
    }

    func end() {
        observations = []
        let left = waiting
        waiting = [:]
        for answer in left.values { answer(nil) }
        web?.configuration.userContentController.removeAllScriptMessageHandlers()
        web?.stopLoading()
        web?.navigationDelegate = nil
        web?.uiDelegate = nil
        web?.removeFromSuperview()
        if web != nil { courier.end() }
        web = nil
        clip.removeFromSuperview()
    }

    // What the app hears.

    private func tell(_ kind: Int, _ body: Body) {
        var body = body
        if let url = body["url"] as? String { body["url"] = Pages.outward(url) }
        pages.send(kind, number, 0, body)
    }

    @discardableResult
    fileprivate func ask(_ kind: Int, _ body: Body, _ answer: @escaping (Body?) -> Void) -> Int {
        lastRequest += 1
        waiting[lastRequest] = answer
        pages.send(kind, number, lastRequest, body)
        return lastRequest
    }

    /// Cancelling must not install another callback while end() drains the page.
    /// A late reply has no recipient, even if Java had already sent the data.
    fileprivate func cancelFetch(_ question: Int, _ job: Int) {
        waiting.removeValue(forKey: question)
        pages.send(Kind.fetch, number, 0, ["id": job, "cancel": true])
    }

    private func changed() {
        guard !told else { return }
        told = true
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            guard let web = self.web, let now = web.backForwardList.currentItem, now.url != web.url, !self.provisional else {
                self.told = false
                return self.state()
            }
            // The address came before the history that goes with it. What the
            // page answers now comes after both.
            web.evaluateJavaScript("0") { [weak self] _, _ in
                self?.told = false
                self?.state()
            }
        }
    }

    /// WebKit may finish a page before its own properties have the title.
    private func state(title: String? = nil) {
        guard let web else { return }
        let list = web.backForwardList
        var back = list.backList
        if let forgotten, let at = back.firstIndex(where: { $0 === forgotten }) {
            back.removeSubrange(..<at)
        } else if let forgotten, forgotten === list.currentItem {
            back = []
        }
        let items = back + (list.currentItem.map { [$0] } ?? []) + list.forwardList
        tell(Kind.state, [
            "url": web.url?.absoluteString ?? "about:blank", "title": title ?? web.title ?? "",
            "progress": Int(web.estimatedProgress * 100), "height": height,
            "index": list.currentItem == nil ? -1 : back.count,
            "history": items.map { ["url": Pages.outward($0.url.absoluteString), "title": $0.title ?? ""] },
        ])
    }

    private func moved(_ url: URL?) {
        let before = address
        address = url
        changed()
        // r1 finishes a page again when only its fragment changes.
        if !provisional, let url, let before, url != before, Page.samePage(url, before) {
            state()
            tell(Kind.finished, ["url": url.absoluteString])
        }
    }

    private static func samePage(_ one: URL, _ other: URL) -> Bool {
        guard one.fragment != other.fragment else { return false }
        func bare(_ url: URL) -> Substring { url.absoluteString.prefix { $0 != "#" } }
        return bare(one) == bare(other)
    }

    // Navigation.

    func webView(_ web: WKWebView, decidePolicyFor action: WKNavigationAction, preferences: WKWebpagePreferences,
                 decisionHandler: @escaping (WKNavigationActionPolicy, WKWebpagePreferences) -> Void) {
        preferences.allowsContentJavaScript = settings["JavaScriptEnabled"] as? Bool ?? false
        guard let url = action.request.url else { return decisionHandler(.cancel, preferences) }
        let main = action.targetFrame?.isMainFrame ?? true
        let asked = !(own && main)
        let named = written && main
        if main { (own, written) = (false, false) }
        let there = named || reaches(url)
        if action.shouldPerformDownload && there {
            tell(Kind.download, ["url": url.absoluteString, "mime": "", "disposition": "", "length": -1])
            return decisionHandler(.cancel, preferences)
        }
        // Only a page of the app goes on to another file of it.
        let shows = Pages.shows(url) || Pages.isFile(url) && (!asked || files)
        let method = action.request.httpMethod ?? "GET"
        let decide = { [weak self] (taken: Bool) in
            if !taken && main {
                if !there { self?.deny(url.absoluteString) } else if !shows { self?.refuse(url.absoluteString) }
            }
            if main && !taken && shows && there { self?.files = named || Pages.isFile(url) }
            decisionHandler(taken || !shows || !there ? .cancel : .allow, preferences)
        }
        let fragment = web.url.map { Page.samePage(url, $0) } ?? false
        guard asked, settings["Client"] as? Bool == true, method != "POST", main || !shows, !fragment,
              action.navigationType != .backForward, action.navigationType != .reload,
              url.scheme != "about", there || main else { return decide(false) }
        ask(Kind.navigate, ["url": Pages.outward(url.absoluteString), "method": method, "main": main, "redirect": provisional,
                            "gesture": action.navigationType == .linkActivated]) { answer in
            // Nobody is left to go anywhere without an answer.
            decide(answer?["override"] as? Bool ?? true)
        }
    }

    func webView(_ web: WKWebView, decidePolicyFor response: WKNavigationResponse,
                 decisionHandler: @escaping (WKNavigationResponsePolicy) -> Void) {
        let url = response.response.url?.absoluteString ?? ""
        let http = response.response as? HTTPURLResponse
        if let status = http?.statusCode, status >= 400 {
            tell(Kind.httpError, ["url": url, "status": status, "main": response.isForMainFrame,
                                  "mime": response.response.mimeType ?? ""])
        }
        guard response.canShowMIMEType else {
            tell(Kind.download, ["url": url, "mime": response.response.mimeType ?? "",
                                 "disposition": http?.value(forHTTPHeaderField: "Content-Disposition") ?? "",
                                 "length": response.response.expectedContentLength])
            return decisionHandler(.cancel)
        }
        decisionHandler(.allow)
    }

    func webView(_ web: WKWebView, didStartProvisionalNavigation navigation: WKNavigation!) {
        provisional = true
        tell(Kind.started, ["url": web.url?.absoluteString ?? "about:blank"])
    }

    func webView(_ web: WKWebView, didCommit navigation: WKNavigation!) {
        provisional = false
        tell(Kind.committed, ["url": web.url?.absoluteString ?? "about:blank"])
    }

    func webView(_ web: WKWebView, didFinish navigation: WKNavigation!) {
        web.evaluateJavaScript("[document.documentElement?.scrollHeight ?? 0, document.title ?? '']") {
            [weak self] value, _ in
            guard let self, self.web === web else { return }
            let seen = value as? [Any] ?? []
            self.height = seen.first as? Int ?? 0
            self.state(title: seen.last as? String)
            self.tell(Kind.finished, ["url": web.url?.absoluteString ?? "about:blank"])
        }
    }

    func webView(_ web: WKWebView, didFail navigation: WKNavigation!, withError error: Error) { failed(error) }

    func webView(_ web: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        failed(error)
    }

    private func failed(_ error: Error) {
        provisional = false
        own = false
        written = false
        let error = error as NSError
        // Refused by the app, replaced by another page, or a download.
        if error.domain == NSURLErrorDomain && error.code == NSURLErrorCancelled { return }
        if error.domain == "WebKitErrorDomain" && error.code == 102 { return }
        let url = (error.userInfo[NSURLErrorFailingURLErrorKey] as? URL)?.absoluteString
            ?? web?.url?.absoluteString ?? ""
        let known: [Int: (Int, String)] = [
            NSURLErrorCannotFindHost: (-2, "net::ERR_NAME_NOT_RESOLVED"),
            NSURLErrorDNSLookupFailed: (-2, "net::ERR_NAME_NOT_RESOLVED"),
            NSURLErrorNotConnectedToInternet: (-2, "net::ERR_INTERNET_DISCONNECTED"),
            NSURLErrorCannotConnectToHost: (-6, "net::ERR_CONNECTION_REFUSED"),
            NSURLErrorNetworkConnectionLost: (-6, "net::ERR_CONNECTION_CLOSED"),
            NSURLErrorTimedOut: (-8, "net::ERR_TIMED_OUT"),
            NSURLErrorHTTPTooManyRedirects: (-9, "net::ERR_TOO_MANY_REDIRECTS"),
            NSURLErrorUnsupportedURL: (-10, "net::ERR_UNKNOWN_URL_SCHEME"),
            NSURLErrorBadURL: (-12, "net::ERR_INVALID_URL"),
            NSURLErrorFileDoesNotExist: (-14, "net::ERR_FILE_NOT_FOUND"),
            NSURLErrorNoPermissionsToReadFile: (-1, "net::ERR_ACCESS_DENIED"),
        ]
        let blocked = error.domain == "WebKitErrorDomain" && error.code == 104
        let secure = (-1206 ... -1200).contains(error.code)
        let (code, words) = blocked ? (-1, "net::ERR_ACCESS_DENIED")
            : secure ? (-11, "net::ERR_SSL_PROTOCOL_ERROR") : known[error.code] ?? (-1, "net::ERR_FAILED")
        print("web: load failed \(error.domain) \(error.code)")
        tell(Kind.failed, ["url": url, "code": code, "description": words, "main": true])
        tell(Kind.finished, ["url": url])
    }

    func webViewWebContentProcessDidTerminate(_ web: WKWebView) {
        print("web: content process ended")
        tell(Kind.failed, ["url": web.url?.absoluteString ?? "", "code": -1, "description": "net::ERR_FAILED",
                           "main": true])
    }

    // What the page asks of the person or of the app.

    func webView(_ web: WKWebView, createWebViewWith configuration: WKWebViewConfiguration,
                 for action: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? {
        // One window, as an app without support for more of them gets.
        if action.request.url.map(Pages.shows) == true { web.load(action.request) }
        return nil
    }

    func webView(_ web: WKWebView, runJavaScriptTextInputPanelWithPrompt text: String, defaultText: String?,
                 initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping (String?) -> Void) {
        if text == secret {
            guard let question = defaultText.flatMap(Pages.object) else { return completionHandler(nil) }
            ask(Kind.call, question) { completionHandler($0.flatMap(Pages.json)) }
            return
        }
        dialog("prompt", text, frame, defaultText ?? "") { completionHandler($0) }
    }

    func webView(_ web: WKWebView, runJavaScriptAlertPanelWithMessage text: String,
                 initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping () -> Void) {
        dialog("alert", text, frame, "") { _ in completionHandler() }
    }

    func webView(_ web: WKWebView, runJavaScriptConfirmPanelWithMessage text: String,
                 initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping (Bool) -> Void) {
        dialog("confirm", text, frame, "") { completionHandler($0 != nil) }
    }

    /// The answer is the text, or nil when it was cancelled.
    private func dialog(_ type: String, _ text: String, _ frame: WKFrameInfo, _ value: String,
                        _ done: @escaping (String?) -> Void) {
        let url = frame.request.url?.absoluteString ?? ""
        ask(Kind.dialog, ["type": type, "message": text, "url": url, "value": value]) { [weak self] answer in
            guard let answer else { return done(nil) }
            guard answer["show"] as? Bool == true, let window = self?.clip.window else {
                return done(answer["result"] as? Bool == true ? answer["text"] as? String ?? "" : nil)
            }
            let alert = NSAlert()
            alert.messageText = frame.securityOrigin.host.isEmpty ? "Page" : frame.securityOrigin.host
            alert.informativeText = String(text.prefix(2000))
            alert.addButton(withTitle: "OK")
            if type != "alert" { alert.addButton(withTitle: "Cancel") }
            let field = NSTextField(frame: NSRect(x: 0, y: 0, width: 260, height: 24))
            field.stringValue = value
            if type == "prompt" { alert.accessoryView = field }
            alert.beginSheetModal(for: window) { done($0 == .alertFirstButtonReturn ? field.stringValue : nil) }
        }
    }

    func webView(_ web: WKWebView, runOpenPanelWith parameters: WKOpenPanelParameters,
                 initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping ([URL]?) -> Void) {
        print("web: a page cannot choose files yet")
        completionHandler(nil)
    }

    func webView(_ web: WKWebView, requestMediaCapturePermissionFor origin: WKSecurityOrigin,
                 initiatedByFrame frame: WKFrameInfo, type: WKMediaCaptureType,
                 decisionHandler: @escaping (WKPermissionDecision) -> Void) {
        decisionHandler(.deny)
    }
}

private final class Pages {
    static var shared: Pages?
    let root = Frame()
    /// Gone with the window. Shared by the pages of the app, and by nobody else.
    let store = WKWebsiteDataStore.nonPersistent()
    private(set) var internet = false
    private(set) var rules: [WKContentRuleList] = []
    private(set) var offline: WKContentRuleList?
    /// Of the pages whose addresses the courier fetches: what is left to WebKit.
    private(set) var sockets: [WKContentRuleList] = []
    /// Points of the window for each pixel of the app.
    private(set) var scale: CGFloat = 0
    private let fd: Int32
    private var source: DispatchSourceRead?
    private let writer = DispatchQueue(label: "aether.web.writer")
    private var bytes = Data()
    private var partial = Data()
    private var pages: [Int: Page] = [:]
    /// Events that the app has seen and has not said whose they are.
    private var gesture: [NSEvent] = [], wheels: [NSEvent] = []
    private var latest: NSEvent?
    /// The page that has the button down, or the scroll of the trackpad.
    private weak var pressed: Page?
    private weak var rolling: Page?
    /// What arrives before the rules are ready. No page loads without them.
    private var held: [(Int, Int, Int, Body)]? = []

    init(_ fd: Int32, _ view: NSView) {
        self.fd = fd
        view.addSubview(root, positioned: .below, relativeTo: nil)
        let source = DispatchSource.makeReadSource(fileDescriptor: fd, queue: .main)
        source.setEventHandler { [weak self] in self?.read() }
        self.source = source
        source.resume()
        // A page over https shows files of the app, as on Android.
        let secure = NSSelectorFromString("_registerURLSchemeAsSecure:")
        // WebKit has one pool, and says so by not letting anybody make another.
        let pool = WKWebViewConfiguration().value(forKey: "processPool") as AnyObject
        for scheme in Pages.files where pool.responds(to: secure) { _ = pool.perform(secure, with: scheme) }
    }

    /// The addresses of the files of the app. WebKit keeps `file` for those of
    /// the Mac, so these have names of their own inside of it.
    static let files = ["aether-file", "aether-content"]

    static func isFile(_ url: URL) -> Bool { files.contains(url.scheme?.lowercased() ?? "") }

    static func inward(_ data: Data) -> Data {
        guard data.range(of: Data("file:///".utf8)) != nil || data.range(of: Data("content://".utf8)) != nil,
              let text = String(data: data, encoding: .utf8) else { return data }
        return Data(inward(text).utf8)
    }

    static func inward(_ text: String) -> String {
        guard text.contains("file:///") || text.contains("content://") else { return text }
        return outward(text).replacingOccurrences(of: "file:///", with: "aether-file:///")
            .replacingOccurrences(of: "content://", with: "aether-content://")
    }

    static func outward(_ text: String) -> String {
        guard text.contains("aether-") else { return text }
        return text.replacingOccurrences(of: "aether-file://", with: "file://")
            .replacingOccurrences(of: "aether-content://", with: "content://")
    }

    /// WebKit lets nobody take the web from it, except for this moment.
    static func catching(_ body: (String) -> Void) {
        guard let method = class_getClassMethod(WKWebView.self, #selector(WKWebView.handlesURLScheme(_:))) else { return }
        let free: @convention(block) (AnyObject, NSString) -> Bool = { _, _ in false }
        let before = method_setImplementation(method, imp_implementationWithBlock(free))
        ["http", "https"].forEach(body)
        method_setImplementation(method, before)
    }

    static func json(_ value: Any) -> String? {
        guard JSONSerialization.isValidJSONObject([value]),
              let data = try? JSONSerialization.data(withJSONObject: value, options: [.fragmentsAllowed, .withoutEscapingSlashes]) else { return nil }
        // Both end a statement of JavaScript, and JSON lets them through.
        return String(decoding: data, as: UTF8.self)
            .replacingOccurrences(of: "\u{2028}", with: "\\u2028").replacingOccurrences(of: "\u{2029}", with: "\\u2029")
    }

    static func object(_ text: String) -> Body? {
        (try? JSONSerialization.jsonObject(with: Data(text.utf8))) as? Body
    }

    static func shows(_ url: URL) -> Bool {
        ["http", "https", "about", "data", "blob"].contains(url.scheme?.lowercased() ?? "")
    }

    /// Whether the address is of the device of the app, which here would be
    /// this Mac.
    static func device(_ url: URL) -> Bool {
        guard ["http", "https"].contains(url.scheme?.lowercased() ?? ""), var host = url.host?.lowercased() else {
            return false
        }
        if host.hasSuffix(".") { host.removeLast() }
        if host == "localhost" || host.hasSuffix(".localhost") { return true }
        var old = in_addr(), new = in6_addr()
        // Also in one number, in octal or in hexadecimal, as WebKit reads them.
        if inet_aton(host, &old) == 1 { return [0, 127].contains(UInt32(bigEndian: old.s_addr) >> 24) }
        if inet_pton(AF_INET6, host, &new) == 1 {
            // Unspecified, loopback, and the IPv4 ones written as IPv6.
            return withUnsafeBytes(of: &new) { $0.prefix(8).allSatisfy { $0 == 0 } }
        }
        return false
    }

    /// The rules stop a request, but WebKit already connects for a navigation
    /// before it reads them. So an address is looked at here as well.
    func reaches(_ url: URL) -> Bool {
        guard ["http", "https"].contains(url.scheme?.lowercased() ?? "") else { return true }
        return internet && url.host != nil && !Pages.device(url)
    }

    func layout(_ area: CGRect, _ pixels: CGFloat) {
        root.frame = area
        scale = pixels > 0 ? area.width / pixels : 0
        for page in pages.values { page.layout() }
    }

    private func whose(_ event: NSEvent) -> Page? {
        let point = root.convert(event.locationInWindow, from: nil)
        return pages.values.first { $0.holds(point) }
    }

    /// An event that the app has just received.
    func pointer(_ event: NSEvent) {
        latest = event
        switch event.type {
        case .leftMouseDown:
            pressed = nil
            gesture = whose(event) == nil ? [] : [event]
        case .leftMouseDragged, .leftMouseUp:
            if let pressed {
                pressed.give(event)
                if event.type == .leftMouseUp { self.pressed = nil }
            } else if !gesture.isEmpty {
                gesture.append(event)
            }
        case .rightMouseDown, .rightMouseUp: whose(event)?.give(event)
        case .scrollWheel:
            // A gesture of the trackpad stays where it began, momentum too.
            if event.phase == .began || event.phase == .mayBegin || event.phase == [] && event.momentumPhase == [] {
                rolling = nil
            }
            if let rolling { return rolling.give(event) }
            guard whose(event) != nil else { return wheels = [] }
            if let first = wheels.first, first.locationInWindow != event.locationInWindow { wheels = [] }
            wheels.append(event)
        default: break
        }
    }

    /// The app says that what it got there is of the page.
    private func take(_ page: Page, _ body: Body) {
        guard let x = body["x"] as? Double, let y = body["y"] as? Double, x.isFinite, y.isFinite else { return }
        let near = { [self] (event: NSEvent) -> Bool in
            let point = root.convert(event.locationInWindow, from: nil)
            return abs(point.x - x * scale) <= 2 && abs(point.y - y * scale) <= 2 && page.holds(point)
        }
        switch body["what"] as? String {
        case "down":
            guard let first = gesture.first, near(first) else { return }
            let events = gesture
            gesture = []
            pressed = events.last?.type == .leftMouseUp ? nil : page
            for event in events { page.give(event) }
        case "cancel":
            if let latest, pressed === page { page.drop(latest) }
            (pressed, gesture) = (nil, [])
        case "wheel":
            guard let last = wheels.last, near(last) else { return }
            let events = wheels
            wheels = []
            for event in events { page.give(event) }
            if last.phase != [] || last.momentumPhase != [] { rolling = page }
        default: break
        }
    }

    /// The picture of the app, clear where its pages are, over them.
    func picture(_ app: CGImage, _ done: @escaping (CGImage?) -> Void) {
        let left = DispatchGroup()
        var parts: [(CGImage, CGRect)] = []
        for page in pages.values {
            left.enter()
            page.picture { image, place in
                if let image { parts.append((image, place)) }
                left.leave()
            }
        }
        left.notify(queue: .main) { [scale] in
            guard scale > 0, let space = CGColorSpace(name: CGColorSpace.sRGB),
                  let all = CGContext(data: nil, width: app.width, height: app.height, bitsPerComponent: 8, bytesPerRow: 0,
                                      space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            else { return done(nil) }
            for (image, place) in parts {
                all.draw(image, in: CGRect(x: place.minX / scale, y: CGFloat(app.height) - place.maxY / scale,
                                           width: place.width / scale, height: place.height / scale))
            }
            all.draw(app, in: CGRect(x: 0, y: 0, width: app.width, height: app.height))
            done(all.makeImage())
        }
    }

    private func read() {
        var piece = [UInt8](repeating: 0, count: 65536)
        while true {
            let size = recv(fd, &piece, piece.count, MSG_DONTWAIT)
            if size < 0 && errno == EINTR { continue }
            if size < 0 && errno == EAGAIN { break }
            guard size > 0 else { return stop("channel ended") }
            bytes.append(contentsOf: piece[..<size])
        }
        while bytes.count >= 20 {
            let head = bytes.withUnsafeBytes { raw in
                (0..<5).map { Int(UInt32(littleEndian: raw.loadUnaligned(fromByteOffset: $0 * 4, as: UInt32.self))) }
            }
            guard head[4] <= 4 * pieceLimit else { return stop("malformed channel") }
            guard bytes.count >= 20 + head[4] else { break }
            partial.append(bytes.dropFirst(20).prefix(head[4]))
            bytes = Data(bytes.dropFirst(20 + head[4]))
            guard partial.count <= messageLimit else { return stop("message too long") }
            if head[3] != 0 { continue }
            let text = partial
            partial = Data()
            guard let body = (try? JSONSerialization.jsonObject(with: text)) as? Body else {
                print("web: message \(head[0]) cannot be read")
                continue
            }
            if head[0] == Kind.hello { prepare(body) }
            else if held != nil { held?.append((head[0], head[1], head[2], body)) }
            else { receive(head[0], head[1], head[2], body) }
        }
    }

    /// The rules come before the first page. Without them there is no page.
    private func prepare(_ body: Body) {
        internet = body["internet"] as? Bool ?? false
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("aether-web-\(getpid())")
        let block = { (filters: [String]) -> String in
            Pages.json(filters.map { ["trigger": ["url-filter": $0], "action": ["type": "block"]] }) ?? ""
        }
        // The addresses that mean the device of the app would be this Mac.
        let mine = { (kinds: [String]) -> [String] in
            ["127\\.", "0\\.", "localhost[:/]", "[^/]*\\.localhost[:/]", "\\[::"].flatMap { host in
                kinds.map { "^\($0)://([^/]*@)?" + host }
            }
        }
        guard let compiler = WKContentRuleListStore(url: folder) else { return stop("no rules") }
        let lists = [("mac", mine(["https?", "wss?"])), ("offline", ["^https?://", "^wss?://", "^ftp://"]),
                     ("sockets", mine(["wss?"])), ("quiet", ["^wss?://", "^ftp://"])]
        var made: [String: WKContentRuleList] = [:]
        let left = DispatchGroup()
        for (name, filters) in lists {
            left.enter()
            compiler.compileContentRuleList(forIdentifier: name, encodedContentRuleList: block(filters)) { list, error in
                if let error { print("web: rules \(error)") }
                made[name] = list
                left.leave()
            }
        }
        // Kept by `shared` for as long as the window.
        left.notify(queue: .main) { [self] in
            guard let mac = made["mac"], let offline = made["offline"], let sockets = made["sockets"],
                  let quiet = made["quiet"] else { return stop("no rules") }
            self.offline = offline
            self.rules = internet ? [mac] : [mac, offline]
            self.sockets = internet ? [sockets] : [quiet]
            let waited = held ?? []
            held = nil
            for (kind, page, request, body) in waited { receive(kind, page, request, body) }
            try? FileManager.default.removeItem(at: folder)
        }
        print("web: open internet=\(internet ? 1 : 0)")
    }

    private func receive(_ kind: Int, _ number: Int, _ request: Int, _ body: Body) {
        switch kind {
        case Kind.open:
            if pages[number] == nil { pages[number] = Page(self, number, body) }
        case Kind.close: pages.removeValue(forKey: number)?.end()
        case Kind.getCookie, Kind.setCookie, Kind.clearCookies: cookies(kind, request, body)
        case Kind.pointer: if let page = pages[number] { take(page, body) }
        default: pages[number]?.receive(kind, request, body)
        }
    }

    private func cookies(_ kind: Int, _ request: Int, _ body: Body) {
        let jar = store.httpCookieStore
        let url = (body["url"] as? String).flatMap { URL(string: $0.contains("://") ? $0 : "https://" + $0) }
        switch kind {
        case Kind.getCookie:
            jar.getAllCookies { [self] all in
                let found = url.map { url in all.filter { Pages.goes($0, to: url) } } ?? []
                let text = found.sorted { $0.path.count > $1.path.count }.map { $0.name + "=" + $0.value }
                send(Kind.reply, 0, request, ["any": !all.isEmpty, "value": text.joined(separator: "; ")])
            }
        case Kind.setCookie:
            guard let url, let value = body["value"] as? String,
                  let cookie = HTTPCookie.cookies(withResponseHeaderFields: ["Set-Cookie": value], for: url).first
            else { return send(Kind.reply, 0, request, ["done": false]) }
            jar.setCookie(cookie) { [self] in send(Kind.reply, 0, request, ["done": true]) }
        default:
            let session = body["session"] as? Bool == true
            jar.getAllCookies { [self] all in
                let left = DispatchGroup()
                let gone = all.filter { !session || $0.isSessionOnly }
                for cookie in gone {
                    left.enter()
                    jar.delete(cookie) { left.leave() }
                }
                left.notify(queue: .main) { [self] in send(Kind.reply, 0, request, ["done": !gone.isEmpty]) }
            }
        }
    }

    static func goes(_ cookie: HTTPCookie, to url: URL) -> Bool {
        guard let host = url.host?.lowercased() else { return false }
        let domain = cookie.domain.lowercased()
        let named = domain.hasPrefix(".") ? host == domain.dropFirst() || host.hasSuffix(domain) : host == domain
        let path = url.path.isEmpty ? "/" : url.path
        let below = path == cookie.path || path.hasPrefix(cookie.path.hasSuffix("/") ? cookie.path : cookie.path + "/")
        return named && below && (!cookie.isSecure || url.scheme == "https")
    }

    func send(_ kind: Int, _ page: Int, _ request: Int, _ body: Body) {
        guard source != nil, let text = Pages.json(body) else { return }
        let all = Array(text.utf8)
        var packet = Data()
        var at = 0
        repeat {
            var end = min(all.count, at + pieceLimit)
            // A character stays whole.
            while end < all.count, all[end] & 0xc0 == 0x80 { end -= 1 }
            for number in [kind, page, request, end < all.count ? 1 : 0, end - at] {
                withUnsafeBytes(of: UInt32(truncatingIfNeeded: number).littleEndian) { packet.append(contentsOf: $0) }
            }
            packet.append(contentsOf: all[at..<end])
            at = end
        } while at < all.count
        let fd = fd
        writer.async {
            packet.withUnsafeBytes { raw in
                var sent = 0
                while sent < raw.count {
                    let size = Darwin.write(fd, raw.baseAddress! + sent, raw.count - sent)
                    if size < 0 && errno == EINTR { continue }
                    guard size > 0 else { return }
                    sent += size
                }
            }
        }
    }

    func stop(_ reason: String) {
        guard let source else { return }
        print("web: \(reason)")
        self.source = nil
        for page in pages.values { page.end() }
        pages = [:]
        held = []
        root.removeFromSuperview()
        // Write first and on its own: Darwin refuses SHUT_RDWR once the session
        // has ended its side, and the writer would stay asleep in a full buffer.
        let fd = fd, writer = writer
        shutdown(fd, SHUT_WR)
        shutdown(fd, SHUT_RD)
        // The writer keeps only the number. Nothing is queued without a source,
        // so this close comes after every message, and before that nobody else
        // gets the number.
        source.setCancelHandler { writer.async { Darwin.close(fd) } }
        source.cancel()
    }
}

/// Takes the channel. Called once, in the main thread.
@_cdecl("aether_web_start")
public func start(_ fd: Int32, _ view: UnsafeMutableRawPointer) {
    signal(SIGPIPE, SIG_IGN)
    Pages.shared = Pages(fd, Unmanaged<NSView>.fromOpaque(view).takeUnretainedValue())
}

/// Where the picture of the app is in the view, and how wide it is in pixels.
@_cdecl("aether_web_layout")
public func layout(_ x: Double, _ y: Double, _ width: Double, _ height: Double, _ pixels: Double) {
    Pages.shared?.layout(CGRect(x: x, y: y, width: width, height: height), pixels)
}

/// An event of the mouse that the view has sent to the app.
@_cdecl("aether_web_pointer")
public func pointer(_ event: UnsafeRawPointer) {
    Pages.shared?.pointer(Unmanaged<NSEvent>.fromOpaque(event).takeUnretainedValue())
}

/// The picture of the app with the pages behind it, for a test.
@_cdecl("aether_web_picture")
public func picture(_ app: UnsafeRawPointer, _ done: @escaping @convention(block) (UnsafeRawPointer?) -> Void) {
    guard let pages = Pages.shared else { return done(nil) }
    pages.picture(Unmanaged<CGImage>.fromOpaque(app).takeUnretainedValue()) { image in
        done(image.map { UnsafeRawPointer(Unmanaged.passUnretained($0).toOpaque()) })
    }
}

@_cdecl("aether_web_stop")
public func stop() { Pages.shared?.stop("window closed") }
