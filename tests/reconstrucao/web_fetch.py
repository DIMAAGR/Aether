"""WF1–6. Use the production schedulers with controlled Android endpoints."""
from pathlib import Path
import os
import subprocess
import tempfile
import unittest
import zipfile
import hashlib

ROOT = Path(__file__).resolve().parents[2]
WEB = ROOT / "src/subsystems/android/web"
PACKAGE = Path("dev/aether/webview")
JAVA = WEB / "provider/java" / PACKAGE
SWIFT = ROOT / "src/platforms/macos/web_pages.swift"

# The platform jar supplies method signatures for unreachable branches. The
# JVM executes only the endpoints below, never Android's throwing stub code.
STUBS = {
    "android.webkit.WebView": """
public class WebView {
    public android.content.Context getContext(){return new android.content.Context();}
    public android.content.res.Resources getResources(){throw new AssertionError();}
}
""",
    "android.webkit.WebResourceRequest": "public interface WebResourceRequest {}",
    "android.webkit.WebViewClient": """
public class WebViewClient {
    public WebResourceResponse shouldInterceptRequest(WebView v, WebResourceRequest r) { return null; }
    public WebResourceResponse shouldInterceptRequest(WebView v, String s) { return null; }
}
""",
    "android.webkit.WebResourceResponse": """
import java.io.InputStream;
public class WebResourceResponse {
    final InputStream data;
    public WebResourceResponse(InputStream data) { this.data=data; }
    public InputStream getData(){return data;}
    public int getStatusCode(){return 0;}
    public String getMimeType(){return null;}
    public String getEncoding(){return null;}
    public java.util.Map<String,String> getResponseHeaders(){return null;}
}
""",
    "android.content.Context": """
public class Context {
    public ContentResolver getContentResolver(){return new ContentResolver();}
    public android.content.res.AssetManager getAssets(){throw new AssertionError();}
    public String getPackageName(){throw new AssertionError();}
}
""",
    "android.content.ContentResolver": """
public class ContentResolver {
    public static java.util.function.Supplier<java.io.InputStream> supplied;
    public java.io.InputStream openInputStream(android.net.Uri uri) throws java.io.FileNotFoundException {
        return supplied.get();
    }
    public String getType(android.net.Uri uri){return "text/plain";}
}
""",
    "android.net.Uri": """
public class Uri {
    public static Uri parse(String address){return new Uri();}
    public String getScheme(){return "content";}
    public String getPath(){throw new AssertionError();}
    public java.util.List<String> getPathSegments(){throw new AssertionError();}
}
""",
    "android.util.Log": """
public class Log { public static int w(String tag,String msg,Throwable e){throw new AssertionError(e);} }
""",
    "android.content.res.Resources": """
public class Resources {
    public static class NotFoundException extends RuntimeException {}
    public int getIdentifier(String a,String b,String c){throw new AssertionError();}
    public java.io.InputStream openRawResource(int n){throw new AssertionError();}
}
""",
    "org.json.JSONObject": """
import java.util.*;
public class JSONObject {
    final Map<String,Object> values=new HashMap<>();
    public JSONObject(){}
    public JSONObject(Map<?,?> m){m.forEach((k,v)->values.put((String)k,v));}
    public JSONObject put(String k,Object v){values.put(k,v);return this;}
    public int optInt(String k){return (int)values.getOrDefault(k,0);}
    public boolean optBoolean(String k){return Boolean.TRUE.equals(values.get(k));}
    public String optString(String k){return optString(k,"");}
    public String optString(String k,String d){return (String)values.getOrDefault(k,d);}
    public JSONObject optJSONObject(String k){return (JSONObject)values.get(k);}
    public boolean has(String k){return values.containsKey(k);}
    public Iterator<String> keys(){return values.keySet().iterator();}
}
""",
}

HARNESS = """
package dev.aether.webview;
import java.io.*;
import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicInteger;
import java.lang.reflect.Field;
import android.webkit.*;
import org.json.JSONObject;
final class Factory { static final String TAG="test"; }
final class Link {
    static JSONObject body(Object... pairs){
        var data=new JSONObject();
        for(int i=0;i<pairs.length;i+=2) data.put((String)pairs[i],pairs[i+1]);
        return data;
    }
}
final class Settings {
    boolean content=true;
    boolean getAllowContentAccess(){return content;}
    boolean getAllowFileAccess(){return false;}
}
final class Page {
    static final class Request implements WebResourceRequest {Request(JSONObject b){}}
    final WebView view=new WebView();
    final Settings settings=new Settings();
    final Map<Integer,JSONObject> answers=new ConcurrentHashMap<>();
    WebViewClient client;
    WebViewClient getWebViewClient(){return client;}
    void answer(int n,JSONObject reply){
        if(answers.put(n,reply)!=null) throw new AssertionError("duplicate answer");
        if(n==11) Test.first.countDown();
        if(n==13) Test.second.countDown();
    }
}
final class Test {
    static final CountDownLatch entered=new CountDownLatch(1), resume=new CountDownLatch(1),
        first=new CountDownLatch(1), second=new CountDownLatch(1);
    static void check(boolean ok,String msg){if(!ok)throw new AssertionError(msg);}
    static void waitFor(CountDownLatch latch){
        try {check(latch.await(10,TimeUnit.SECONDS),"unreached checkpoint");}
        catch(InterruptedException e){throw new AssertionError(e);}
    }
    static void pause(){entered.countDown();waitFor(resume);}
    static class Stream extends InputStream {
        final AtomicInteger closes=new AtomicInteger();
        public void close(){closes.incrementAndGet();}
        public int read(){pause();return -1;}
    }
    // Drain both real pools in dependency order, once per isolated JVM.
    static void drain() throws Exception {
        for(String name:new String[]{"QUESTIONS","READERS"}){
            Field field=Fetch.class.getDeclaredField(name);
            field.setAccessible(true);
            ExecutorService pool=(ExecutorService)field.get(null);
            pool.shutdown();
            check(pool.awaitTermination(10,TimeUnit.SECONDS),"executor stuck");
        }
    }
    public static void main(String[] args)throws Exception {
        var errors=new ConcurrentLinkedQueue<Throwable>();
        Thread.setDefaultUncaughtExceptionHandler((thread,error)->{
            error.printStackTrace();
            errors.add(error);
        });
        String mode=args[0];
        var page=new Page();
        var fetch=new Fetch(page);
        var old=new Stream();
        var replacement=new Stream();
        var requests=new AtomicInteger();
        page.client=new WebViewClient(){
            public WebResourceResponse shouldInterceptRequest(WebView v,WebResourceRequest body){
                int count=requests.incrementAndGet();
                if(mode.equals("content"))return null;
                if(!mode.equals("replace"))pause();
                return new WebResourceResponse(count==1?old:replacement);
            }
        };
        android.content.ContentResolver.supplied=()->{pause();return old;};
        JSONObject ask=Link.body("id",7);
        fetch.asked(11,ask);
        if(mode.equals("replace")){
            waitFor(first);
            fetch.asked(12,Link.body("id",7,"next",true));
        }
        waitFor(entered);
        if(mode.equals("end"))fetch.end();
        else fetch.asked(14,Link.body("id",7,"cancel",true));
        if(mode.equals("replace")){
            fetch.asked(13,ask);
            waitFor(second);
        }
        if(mode.equals("content")){
            page.settings.content=false;
            fetch.asked(13,Link.body("id",9));
            waitFor(second);
            check(page.answers.get(13).optInt("error")==-1102,"access not denied");
        }
        resume.countDown();
        drain();
        check(errors.isEmpty(),"worker failure");
        check(old.closes.get()==1,"revoked stream close count "+old.closes);
        check(replacement.closes.get()==0,"stale EOF closed replacement");
        check(!page.answers.containsKey(mode.equals("replace")?12:11),"late payload");
        if(!mode.equals("end"))check(page.answers.containsKey(14),"cancel not acknowledged");
        if(mode.equals("replace"))check(page.answers.get(13).optInt("status")==200,"replacement head");
        fetch.end();
        fetch.end();
        check(old.closes.get()==1,"duplicate close");
        check(replacement.closes.get()==(mode.equals("replace")?1:0),"replacement leaked");
        System.out.println(mode+" intercepts="+requests+" replies="+page.answers.keySet()+
                " closes="+old.closes+"/"+replacement.closes);
    }
}
"""


class WebFetch(unittest.TestCase):
    def run_case(self, name):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            files = list(JAVA.glob("Fetch*.java"))
            for cls, source in STUBS.items():
                path = root / (cls.split(".")[-1] + ".java")
                path.write_text("package " + cls.rsplit(".", 1)[0] + ";\n" + source)
                files.append(path)
            harness = root / "Test.java"
            harness.write_text(HARNESS)
            subprocess.run(["bash", "-ec", """
                . tests/fixtures/java-toolchain.sh
                "$javac" -J-Xmx128m --release 11 -cp "$android_jar" -d "$1" "${@:2}"
                "$java_home/bin/java" -Xmx64m -ea -cp "$1:$android_jar" dev.aether.webview.Test "$CASE"
                """, "wf", root, harness, *files], cwd=ROOT, env=dict(os.environ, CASE=name),
                timeout=55, check=True)

    def test_cancel(self):
        self.run_case("cancel")

    def test_end(self):
        self.run_case("end")

    def test_replace(self):
        self.run_case("replace")

    def test_content(self):
        self.run_case("content")

    # The Swift pilot builds production methods against small task and channel spies.
    def test_courier(self):
        swift = SWIFT.read_text()

        def part(a, b):
            start = swift.index(a, swift.index("private final class Courier"))
            return swift[start:swift.index(b, start)]

        source = """
import Foundation
typealias Body = [String:Any]
enum Kind { static let fetch = 77 }
final class WKWebView {}
final class WKURLSchemeTask {
    var request = URLRequest(url:URL(fileURLWithPath:"/probe"))
    var received = 0
    var stop: (() -> Void)?
    func didReceive(_ response: URLResponse) { received += 1; stop?() }
    func didReceive(_ data: Data) { received += 1; stop?() }
    func didFinish() { received += 10 }
    func didFailWithError(_ error: Error) { received += 100 }
}
final class Pages {
    static func isFile(_ url: URL) -> Bool { true }
    static func outward(_ value: String) -> String { value }
    static func device(_ url: URL) -> Bool { false }
    static func inward(_ value: Data) -> Data { value }
    var sent:[(Int,Body)] = []
    func send(_ kind:Int, _ number:Int, _ id:Int, _ body:Body){sent.append((id,body))}
}
final class Page {
    let files = true, pages = Pages(), number = 1
    var waiting:[Int:(Body?) -> Void] = [:]
    var lastRequest = 0
""" + part("    fileprivate func ask(", "    private func changed()") + """
}
final class Courier {
""" + part("    final class Job {", "    private lazy var session:") + """
    func go(_ job:Job){exit(4)}
""" + part("    init(_ page: Page) { self.page = page }", "    func end() {") + part(
            "    private func drop(_ job: Job)", "    // From the network.") + """
}
for scenario in 0...2 {
    let task = WKURLSchemeTask(), web = WKWebView(), page = Page()
    let courier = Courier(page)
    courier.webView(web, start: task)
    if scenario > 0 {
        task.stop = { courier.webView(web, stop: task) }
        if scenario == 2 { task.stop = nil }
        page.waiting.removeValue(forKey: 1)?(["status":200])
        if scenario == 2 {
            task.stop = { courier.webView(web, stop: task) }
            page.waiting.removeValue(forKey: 2)?(["data":"QQ==","end":true])
        }
    }
    courier.webView(web, stop: task)
    let sent = page.pages.sent
    print("scenario",scenario,"pending",page.waiting.count,"messages",sent.count,"events",task.received)
    if !page.waiting.isEmpty || sent.count != (scenario==2 ? 3:2) ||
        sent.last?.0 != 0 || sent.last?.1["cancel"] as? Bool != true || task.received != scenario {exit(1)}
}
"""
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "main.swift"
            path.write_text(source)
            subprocess.run(["xcrun", "swift", path], timeout=80, check=True)

    def test_dex(self):
        # Verify the bytes that the ZIP admission code will actually read.
        # Signing keys intentionally differ across the two builds.
        digests = []
        for _ in range(2):
            with tempfile.TemporaryDirectory() as tmp:
                subprocess.run(["sh", WEB / "provider/build.sh", tmp], check=True, timeout=90)
                with zipfile.ZipFile(Path(tmp) / "aether-webview.apk") as apk:
                    self.assertEqual([n for n in apk.namelist() if n.endswith(".dex")], ["classes.dex"])
                    digests.append(hashlib.sha256(apk.read("classes.dex")).hexdigest())
        self.assertEqual(*digests)
        self.assertIn(f'const CODE_SHA256: &str = "{digests[0]}";', (WEB / "provider.rs").read_text())
