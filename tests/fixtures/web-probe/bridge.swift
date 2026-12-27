// AET-226. Can a page get an answer from the host in the same statement, as
// @JavascriptInterface gives on Android? A prompt() is the only question that
// WebKit answers before the next statement. Local page, no network, no window.
import AppKit
import WebKit

final class Bridge: NSObject, WKUIDelegate, WKNavigationDelegate {
    let web: WKWebView
    override init() {
        let setup = WKWebViewConfiguration()
        setup.websiteDataStore = .nonPersistent()
        setup.userContentController.addUserScript(WKUserScript(source: """
        window.app = { ask: (n) => prompt('aether:' + n) };
        """, injectionTime: .atDocumentStart, forMainFrameOnly: true))
        web = WKWebView(frame: NSRect(x: 0, y: 0, width: 412, height: 800), configuration: setup)
        super.init()
        web.uiDelegate = self
        web.navigationDelegate = self
    }
    func webView(_ view: WKWebView, runJavaScriptTextInputPanelWithPrompt text: String, defaultText: String?,
                 initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping (String?) -> Void) {
        // Later, as an answer that comes from another process would.
        DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(text.hasSuffix("late") ? 50 : 0)) {
            completionHandler("answer to " + text.dropFirst(7))
        }
    }
    func webView(_ view: WKWebView, didFinish navigation: WKNavigation!) {
        view.evaluateJavaScript("""
        (() => { const first = app.ask('now'), late = app.ask('late'); const t = performance.now();
          for (let i = 0; i < 500; i++) app.ask('n');
          return [first, late, ((performance.now() - t) / 500).toFixed(3) + ' ms per call'].join(' | '); })()
        """) { value, error in
            print(value ?? "error \(String(describing: error))")
            view.takeSnapshot(with: nil) { image, _ in
                print("snapshot \(image?.size.width ?? 0)x\(image?.size.height ?? 0)")
                DispatchQueue.main.asyncAfter(deadline: .now() + 6) { exit(0) }
            }
        }
    }
}
setvbuf(stdout, nil, _IONBF, 0)
NSApplication.shared.setActivationPolicy(.prohibited)
let bridge = Bridge()
bridge.web.loadHTMLString("<h1>Página local</h1><input value='teste'>", baseURL: nil)
NSApplication.shared.run()
