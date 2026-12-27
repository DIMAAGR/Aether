// Loads a page in WebKit without a window on screen, an account or stored data.
import AppKit
import WebKit
final class Probe: NSObject, WKNavigationDelegate, WKScriptMessageHandler {
    let web: WKWebView; let out: String; var hops = 0
    init(_ agent: String?, _ out: String) {
        let c = WKWebViewConfiguration(); c.websiteDataStore = .nonPersistent()
        let bridge = """
        window.mm = new Proxy({}, { has: () => true, get: (_, n) => (...a) => {
          window.webkit.messageHandlers.mm.postMessage(String(n));
          return ({getAccounts:'[]',getAllowedDomains:'[]',getAndroidId:'0',getAuthModuleVersionCode:252432038,getBuildVersionSdk:35,getPhoneNumber:null,getPlayServicesVersionCode:252432038,hasPhoneNumber:false,hasTelephony:false,isUserOwner:true,getDroidGuardResult:''})[n]; } });
        """
        c.userContentController.addUserScript(WKUserScript(source: bridge, injectionTime: .atDocumentStart, forMainFrameOnly: true))
        web = WKWebView(frame: NSRect(x: 0, y: 0, width: 412, height: 800), configuration: c); self.out = out
        super.init(); c.userContentController.add(self, name: "mm"); web.navigationDelegate = self; web.customUserAgent = agent
    }
    func userContentController(_ u: WKUserContentController, didReceive m: WKScriptMessage) { print("mm.\(m.body)") }
    func webView(_ w: WKWebView, decidePolicyFor r: WKNavigationResponse, decisionHandler: @escaping (WKNavigationResponsePolicy) -> Void) {
        if let h = r.response as? HTTPURLResponse, r.isForMainFrame { print("http \(h.statusCode) \(h.url?.host ?? "")\(h.url?.path ?? "")") }
        decisionHandler(.allow)
    }
    func webView(_ w: WKWebView, didFail n: WKNavigation!, withError e: Error) { print("fail \(e.localizedDescription)") }
    func webView(_ w: WKWebView, didFailProvisionalNavigation n: WKNavigation!, withError e: Error) { print("fail \(e.localizedDescription)") }
    func finish() {
        web.evaluateJavaScript("document.title + ' | ' + document.body.innerText.slice(0,400).replace(/\\n+/g,' / ')") { v, _ in
            print("text \(v ?? "")")
            self.web.configuration.websiteDataStore.httpCookieStore.getAllCookies { c in
                print("cookies readable by the host: \(c.map { $0.name }.sorted())")  // names only
                self.web.takeSnapshot(with: nil) { image, _ in
                    if let t = image?.tiffRepresentation, let p = NSBitmapImageRep(data: t)?.representation(using: .png, properties: [:]) { try? p.write(to: URL(fileURLWithPath: self.out)) }
                    exit(0)
                }
            }
        }
    }
}
setvbuf(stdout, nil, _IONBF, 0)
let a = CommandLine.arguments; let app = NSApplication.shared; app.setActivationPolicy(.prohibited)
let p = Probe(a[2] == "-" ? nil : a[2], a[3]); p.web.load(URLRequest(url: URL(string: a[1])!))
DispatchQueue.main.asyncAfter(deadline: .now() + 14) { p.finish() }
app.run()
