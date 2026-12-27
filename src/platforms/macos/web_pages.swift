// The pages of an app, drawn by WebKit inside its window (AET-226). This is a
// library of its own: the window opens it with the first message, so an app
// without pages never loads WebKit. The messages and their numbers are those
// of src/subsystems/android/web/mod.rs.
import AppKit
import WebKit

private enum Kind {
    static let hello = 0, open = 1, close = 2, place = 3, load = 4, command = 5, evaluate = 6
    static let setting = 7, objects = 8, move = 9, getCookie = 10, setCookie = 11, clearCookies = 12, answer = 13
    static let started = 64, committed = 65, finished = 66, state = 67, failed = 68, reply = 69
    static let call = 70, navigate = 71, dialog = 72, httpError = 73, download = 74
}

private typealias Body = [String: Any]

/// Bytes of text in a piece, and in a whole message.
private let pieceLimit = 60_000, messageLimit = 64 << 20

/// Only its pages take the mouse. The rest of the window is the app's.
private final class Frame: NSView {
    override var isFlipped: Bool { true }
    /// Windows of the app in front of the page, and whether they take it all.
    var over: [CGRect] = [], modal = false
    override func hitTest(_ point: NSPoint) -> NSView? {
        let here = convert(point, from: superview)
        if modal || over.contains(where: { $0.contains(here) }) { return nil }
        let found = super.hitTest(point)
        return found === self ? nil : found
    }
    // What a page leaves unused does not become typing or clicks of the app.
    // Escape does: it is the back key.
    override func keyDown(with event: NSEvent) { if event.keyCode == 53 { super.keyDown(with: event) } }
    override func keyUp(with event: NSEvent) { if event.keyCode == 53 { super.keyUp(with: event) } }
    override func mouseDown(with event: NSEvent) {}
    override func mouseDragged(with event: NSEvent) {}
    override func mouseUp(with event: NSEvent) {}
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

/// How dark a dialog of the app makes the page. It takes no click.
private final class Shade: NSView {
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
}

/// A click in a window without the focus counts here as it does in the app.
private final class View: WKWebView {
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool {
        window?.contentView?.acceptsFirstMouse(for: event) ?? false
    }
}

private final class Page: NSObject, WKNavigationDelegate, WKUIDelegate {
    private unowned let pages: Pages
    private let number: Int
    private let density: CGFloat
    private var agent: String
    private var web: WKWebView?
    private let clip = Frame(), shade = Shade()
    /// The keyboard was in the page when a dialog of the app opened.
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
        shade.wantsLayer = true
        clip.addSubview(shade)
        pages.root.addSubview(clip)
    }

    /// Made with the first page, when the app has already said how it wants it.
    private func view() -> WKWebView {
        if let web { return web }
        let setup = WKWebViewConfiguration()
        setup.websiteDataStore = pages.store
        setup.preferences.javaScriptCanOpenWindowsAutomatically =
            settings["JavaScriptCanOpenWindowsAutomatically"] as? Bool ?? false
        setup.mediaTypesRequiringUserActionForPlayback =
            settings["MediaPlaybackRequiresUserGesture"] as? Bool ?? true ? .all : []
        let made = View(frame: CGRect(x: 0, y: 0, width: 412, height: 800), configuration: setup)
        made.navigationDelegate = self
        made.uiDelegate = self
        made.customUserAgent = agent
        clip.addSubview(made, positioned: .below, relativeTo: shade)
        web = made
        for rules in pages.rules { setup.userContentController.add(rules) }
        block()
        scripts()
        observations = [
            made.observe(\.estimatedProgress) { [weak self] _, _ in self?.changed() },
            made.observe(\.title) { [weak self] _, _ in self?.changed() },
            made.observe(\.url) { [weak self] view, _ in self?.moved(view.url) },
        ]
        layout()
        return made
    }

    private func block() {
        guard let web, let rules = pages.offline, settings["BlockNetworkLoads"] as? Bool == true else { return }
        web.configuration.userContentController.add(rules)
    }

    private func scripts() {
        guard let content = web?.configuration.userContentController else { return }
        content.removeAllUserScripts()
        func add(_ source: String) {
            content.addUserScript(WKUserScript(source: source, injectionTime: .atDocumentStart, forMainFrameOnly: false))
        }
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
        leaveRoom(scale)
        guard let web else { return }
        web.frame = CGRect(x: -left, y: -top, width: number("width") * scale, height: number("height") * scale)
        let zoom = scale * density * CGFloat(settings["TextZoom"] as? Int ?? 100) / 100
        if abs(web.pageZoom - zoom) > 0.001 { web.pageZoom = zoom }
    }

    /// The page is above the picture of the app, so it opens where the app
    /// has a window in front, and is as dark there as the rest of the app.
    private func leaveRoom(_ scale: CGFloat) {
        let rects = place["over"] as? [[CGFloat]] ?? []
        clip.over = rects.filter { $0.count == 4 }.map {
            CGRect(x: $0[0] * scale - clip.frame.minX, y: $0[1] * scale - clip.frame.minY,
                   width: ($0[2] - $0[0]) * scale, height: ($0[3] - $0[1]) * scale)
        }
        clip.modal = place["modal"] as? Bool ?? false
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        shade.frame = clip.bounds
        shade.layer?.backgroundColor = CGColor(gray: 0, alpha: min(max(place["dim"] as? CGFloat ?? 0, 0), 1))
        if clip.over.isEmpty {
            clip.layer?.mask = nil
        } else {
            let mask = clip.layer?.mask as? CAShapeLayer ?? CAShapeLayer()
            let left = clip.over.reduce(CGPath(rect: clip.bounds, transform: nil)) {
                $0.subtracting(CGPath(rect: $1, transform: nil))
            }
            (mask.frame, mask.path) = (clip.bounds, left)
            clip.layer?.mask = mask
        }
        CATransaction.commit()
        guard let window = clip.window, let first = window.firstResponder as? NSView else { return }
        if clip.modal, first.isDescendant(of: clip) {
            typing = true
            window.makeFirstResponder(pages.root.superview)
        } else if !clip.modal, typing {
            typing = false
            if first === pages.root.superview { window.makeFirstResponder(web) }
        }
    }

    func receive(_ kind: Int, _ request: Int, _ body: Body) {
        switch kind {
        case Kind.place:
            place = body
            layout()
        case Kind.load: load(body)
        case Kind.command: command(body["name"] as? String ?? "")
        case Kind.evaluate:
            view().evaluateJavaScript(body["script"] as? String ?? "") { [weak self] value, _ in
                guard request != 0, let self else { return }
                let text = value.flatMap(Pages.json) ?? "null"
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
        case Kind.objects:
            objects = body as? [String: [String]] ?? [:]
            scripts()
        case Kind.move:
            guard let web, let item = web.backForwardList.item(at: body["steps"] as? Int ?? 0) else { return }
            web.go(to: item)
        case Kind.answer: waiting.removeValue(forKey: request)?(body)
        default: print("web: message \(kind) ignored")
        }
    }

    private func load(_ body: Body) {
        let web = view()
        if let encoded = body["data"] as? String, let data = Data(base64Encoded: encoded) {
            // A page of a file would ask WebKit for the files of the Mac.
            var base = URL(string: body["base"] as? String ?? "about:blank") ?? URL(string: "about:blank")!
            if base.isFileURL {
                print("web: page of a file without its folder")
                base = URL(string: "about:blank")!
            }
            own = true
            written = true
            let mime = body["mime"] as? String ?? "text/html", charset = body["charset"] as? String ?? "UTF-8"
            if base.scheme == "http" || base.scheme == "https" {
                // Only this one gets a place in the history, as on Android.
                web.loadSimulatedRequest(URLRequest(url: base), response: URLResponse(
                    url: base, mimeType: mime, expectedContentLength: data.count, textEncodingName: charset),
                    responseData: data)
            } else {
                web.load(data, mimeType: mime, characterEncodingName: charset, baseURL: base)
            }
            return
        }
        let text = body["url"] as? String ?? ""
        guard let url = URL(string: text), Pages.shows(url) else {
            refuse(text)
            return
        }
        guard pages.reaches(url) else { return deny(text) }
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
        web?.stopLoading()
        web?.navigationDelegate = nil
        web?.uiDelegate = nil
        web?.removeFromSuperview()
        web = nil
        clip.removeFromSuperview()
    }

    // What the app hears.

    private func tell(_ kind: Int, _ body: Body) { pages.send(kind, number, 0, body) }

    private func ask(_ kind: Int, _ body: Body, _ answer: @escaping (Body?) -> Void) {
        lastRequest += 1
        waiting[lastRequest] = answer
        pages.send(kind, number, lastRequest, body)
    }

    private func changed() {
        guard !told else { return }
        told = true
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            self.told = false
            self.state()
        }
    }

    private func state() {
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
            "url": web.url?.absoluteString ?? "about:blank", "title": web.title ?? "",
            "progress": Int(web.estimatedProgress * 100), "height": height,
            "index": list.currentItem == nil ? -1 : back.count,
            "history": items.map { ["url": $0.url.absoluteString, "title": $0.title ?? ""] },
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
        let there = named || pages.reaches(url)
        if action.shouldPerformDownload && there {
            tell(Kind.download, ["url": url.absoluteString, "mime": "", "disposition": "", "length": -1])
            return decisionHandler(.cancel, preferences)
        }
        let shows = Pages.shows(url)
        let method = action.request.httpMethod ?? "GET"
        let decide = { [weak self] (taken: Bool) in
            if !taken && main {
                if !there { self?.deny(url.absoluteString) } else if !shows { self?.refuse(url.absoluteString) }
            }
            decisionHandler(taken || !shows || !there ? .cancel : .allow, preferences)
        }
        let fragment = web.url.map { Page.samePage(url, $0) } ?? false
        guard asked, settings["Client"] as? Bool == true, method != "POST", main || !shows, !fragment,
              action.navigationType != .backForward, action.navigationType != .reload,
              url.scheme != "about", there || main else { return decide(false) }
        ask(Kind.navigate, ["url": url.absoluteString, "method": method, "main": main, "redirect": provisional,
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
        web.evaluateJavaScript("document.documentElement ? document.documentElement.scrollHeight : 0") {
            [weak self] value, _ in
            guard let self, self.web === web else { return }
            self.height = value as? Int ?? 0
            self.state()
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
    /// Points of the window for each pixel of the app.
    private(set) var scale: CGFloat = 0
    private let fd: Int32
    private var source: DispatchSourceRead?
    private let writer = DispatchQueue(label: "aether.web.writer")
    private var bytes = Data()
    private var partial = Data()
    private var pages: [Int: Page] = [:]
    /// What arrives before the rules are ready. No page loads without them.
    private var held: [(Int, Int, Int, Body)]? = []

    init(_ fd: Int32, _ view: NSView) {
        self.fd = fd
        view.addSubview(root, positioned: .below, relativeTo: nil)
        let source = DispatchSource.makeReadSource(fileDescriptor: fd, queue: .main)
        source.setEventHandler { [weak self] in self?.read() }
        self.source = source
        source.resume()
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

    /// The rules stop a request, but WebKit already connects for a navigation
    /// before it reads them. So an address is looked at here as well.
    func reaches(_ url: URL) -> Bool {
        guard ["http", "https"].contains(url.scheme?.lowercased() ?? "") else { return true }
        guard internet, var host = url.host?.lowercased() else { return false }
        if host.hasSuffix(".") { host.removeLast() }
        if host == "localhost" || host.hasSuffix(".localhost") { return false }
        var old = in_addr(), new = in6_addr()
        // Also in one number, in octal or in hexadecimal, as WebKit reads them.
        if inet_aton(host, &old) == 1 { return ![0, 127].contains(UInt32(bigEndian: old.s_addr) >> 24) }
        if inet_pton(AF_INET6, host, &new) == 1 {
            // Unspecified, loopback, and the IPv4 ones written as IPv6.
            return !withUnsafeBytes(of: &new) { $0.prefix(8).allSatisfy { $0 == 0 } }
        }
        return true
    }

    func layout(_ area: CGRect, _ pixels: CGFloat) {
        root.frame = area
        scale = pixels > 0 ? area.width / pixels : 0
        for page in pages.values { page.layout() }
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
        let mine = ["127\\.", "0\\.", "localhost[:/]", "[^/]*\\.localhost[:/]", "\\[::"]
            .flatMap { ["^https?://([^/]*@)?" + $0, "^wss?://([^/]*@)?" + $0] }
        guard let compiler = WKContentRuleListStore(url: folder) else { return stop("no rules") }
        // Kept by `shared` for as long as the window.
        compiler.compileContentRuleList(forIdentifier: "mac", encodedContentRuleList: block(mine)) { [self] mac, first in
            compiler.compileContentRuleList(forIdentifier: "offline", encodedContentRuleList:
                block(["^https?://", "^wss?://", "^ftp://"])) { [self] offline, second in
                guard let mac, let offline else {
                    print("web: rules \(String(describing: first ?? second))")
                    return stop("no rules")
                }
                self.offline = offline
                self.rules = internet ? [mac] : [mac, offline]
                let left = held ?? []
                held = nil
                for (kind, page, request, body) in left { receive(kind, page, request, body) }
                try? FileManager.default.removeItem(at: folder)
            }
        }
        print("web: open internet=\(internet ? 1 : 0)")
    }

    private func receive(_ kind: Int, _ number: Int, _ request: Int, _ body: Body) {
        switch kind {
        case Kind.open:
            if pages[number] == nil { pages[number] = Page(self, number, body) }
        case Kind.close: pages.removeValue(forKey: number)?.end()
        case Kind.getCookie, Kind.setCookie, Kind.clearCookies: cookies(kind, request, body)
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

    private static func goes(_ cookie: HTTPCookie, to url: URL) -> Bool {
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
        shutdown(fd, SHUT_RDWR)
        let fd = fd
        source.setCancelHandler { Darwin.close(fd) }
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

@_cdecl("aether_web_stop")
public func stop() { Pages.shared?.stop("window closed") }
