"""AET-249. Compile only the production boundaries under review, with inert peers."""
import hashlib
from pathlib import Path
import re
import subprocess
import tempfile
import unittest

from .web_fetch import JAVA, SWIFT, ROOT


def between(source, start, end):
    begin = source.index(start)
    return source[begin:source.index(end, begin)]


def compile_java(code):
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "Test.java"
        path.write_text("import java.util.*;\nimport java.util.function.*;\n" + code)
        subprocess.run(["bash", "-ec", """
            . tests/fixtures/java-toolchain.sh
            "$javac" -J-Xmx128m --release 11 "$1/Test.java"
            "$java_home/bin/java" -Xmx64m -ea -cp "$1" Test
            """, "wp", tmp], cwd=ROOT, check=True, timeout=45)


def callback(control):
    page = (JAVA / "Page.java").read_text()
    evaluate = between(page, "    public void evaluateJavaScript(", "    public void stopLoading(")
    visual = between(page, "    public void insertVisualStateCallback(", "    public void documentHasImages(")
    compile_java("""
class JSONObject {
    boolean optBoolean(String key) {return key.equals("ready");}
    String optString(String key,String d){return d;}
}
interface ValueCallback<T> {void onReceiveValue(T value);}
class WebView { interface VisualStateCallback {void onComplete(long id);} }
class Kind {static final int EVALUATE=6, COMMAND=5;}
class Link {
    Consumer<JSONObject> visual;
    static JSONObject body(Object... args){return new JSONObject();}
    void send(int k,int n,int r,JSONObject b) {}
    void ask(int k,int n,JSONObject b, Consumer<JSONObject> answer){
        if(k==Kind.EVALUATE) answer.accept(new JSONObject());
        else if(k==Kind.COMMAND) visual=answer;
        else throw new AssertionError();
    }
}
class Test {
    final Link link=new Link();
    final int number=7;
    boolean destroyed;
    final List<Runnable> queue=new ArrayList<>();
    class Handler {void post(Runnable r){queue.add(r);}}
    final Handler main=new Handler();
    void drain(){for(Runnable r:queue) r.run();queue.clear();}
""" + evaluate + visual + """
    void scenario() {
        List<Long> seen = new ArrayList<>();
""" + control + """
    }
    public static void main(String[] args){new Test().scenario();}
}
""")


class WebPage(unittest.TestCase):
    def test_visual(self):
        callback("""
        insertVisualStateCallback(4294967299L,seen::add);
        drain();
        assert seen.isEmpty():"JavaScript is not a frame";
        link.visual.accept(new JSONObject());
        assert seen.isEmpty():"delivered on Binder";
        drain();
        assert seen.equals(List.of(4294967299L));
        insertVisualStateCallback(4L,seen::add);
        link.visual.accept(null);
        drain();
        assert seen.size()==1;
""")

    def test_posted(self):
        callback("""
        evaluateJavaScript("1",x->seen.add(1L));
        drain();
        assert seen.equals(List.of(1L));
        evaluateJavaScript("2",x->seen.add(2L));
        destroyed=true;
        drain();
        assert seen.equals(List.of(1L)):"posted callback outlived its page";
""")

    def test_pending(self):
        link = (JAVA / "Link.java").read_text()
        fields = between(link, "    private final Map<Integer, Page> open", "    private Link(")
        methods = between(link, "    synchronized int add(", "    synchronized boolean send(")
        route = next(line for line in link.splitlines() if "if (kind == Kind.REPLY) answer =" in line)
        end = link[link.index("    private void end()"):]
        compile_java("""
class Page {
    int closed;
    final Page fetch=this;
    void end(){assert !Thread.holdsLock(Test.instance); closed++;}
}
class Kind {static final int REPLY=69;}
class JSONObject {}
class Test {
    static final Test instance=new Test();
    boolean send(int k,int p,int r,JSONObject b){return true;}
""" + fields + methods + """
    void reply(int number,int request){
        int kind=Kind.REPLY;
        Consumer<JSONObject> answer=null;
        synchronized(this){
""" + route + """
        }
        if(answer!=null)answer.accept(new JSONObject());
    }
    public static void main(String[] args){
        Test t=instance;
        Page a=new Page(),b=new Page();
        int x=t.add(a), y=t.add(b);
        List<Integer> seen=new ArrayList<>();
        t.ask(5,x,new JSONObject(),reply->seen.add(1));
        t.ask(6,y,new JSONObject(),reply->seen.add(2));
        t.ask(10,0,new JSONObject(),reply->seen.add(3));
        t.reply(y,1);
        assert seen.isEmpty():"wrong page consumed answer";
        t.reply(x,1);
        t.reply(x,1);
        assert seen.equals(List.of(1));
        t.remove(y);
        assert t.waiting.size()==1:"orphan pending callback";
        t.reply(y,2);
        t.reply(0,3);
        assert seen.equals(List.of(1,3));
        t.end();
        t.end();
        assert a.closed==1;
        t.ask(10,0,new JSONObject(),reply->{assert reply==null;seen.add(4);});
        assert seen.equals(List.of(1,3,4));
    }
""" + end)

    def test_snapshot(self):
        swift = SWIFT.read_text()
        route = between(swift, "        case Kind.command:", "        case Kind.evaluate:")
        methods = between(swift, "    private func visualState(", "    func receive(") if (
            "    private func visualState(" in swift) else ""
        source = """
import Foundation
import CoreGraphics
typealias Body=[String:Any]
enum Kind { static let command=5, reply=69 }
class WKSnapshotConfiguration {
    var afterScreenUpdates=false
    var rect=CGRect.zero
}
class Web {
    var frames:[(Int?,Error?)->Void]=[]
    func takeSnapshot(with c:WKSnapshotConfiguration,completionHandler:@escaping(Int?,Error?)->Void) {
        if !c.afterScreenUpdates || c.rect.size != CGSize(width:1,height:1) {exit(4)}
        frames.append(completionHandler)
    }
}
class Pages {
    var seen:[Int]=[]
    func send(_ kind:Int,_ number:Int,_ request:Int,_ body:Body){
        if kind != Kind.reply || number != 7 { exit(5) }
        seen.append(body["ready"] as? Bool == true ? request : -request)
    }
}
class Page {
    var web:Web?=Web()
    func view()->Web { web! }
    let pages=Pages(),number=7
    func command(_ name:String){}
""" + methods + """
    func receive(_ request:Int) {
        let body:Body=["name":"visualState"]
        switch Kind.command {
""" + route + """
        default:break
        }
    }
}
let page=Page(), web=page.web!
page.receive(11)
page.receive(12)
if !page.pages.seen.isEmpty || web.frames.count != 2 {exit(1)}
web.frames[1](nil,nil)
web.frames[0](1,nil)
if page.pages.seen != [-12,11] {exit(2)}
page.receive(13)
page.web=nil
web.frames[2](1,nil)
if page.pages.seen != [-12,11] {exit(3)}
"""
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "main.swift"
            path.write_text(source)
            subprocess.run(["xcrun", "swift", path], timeout=75, check=True)

    def test_history(self):
        history = JAVA / "PageHistory.java"
        self.assertTrue(history.is_file(), "history is still private to Page")
        source = history.read_text()
        compile_java("""
class Bitmap {}
class JSONArray {
    final String value;
    JSONArray(String value){this.value=value;}
    int length(){return 1;}
    JSONObject optJSONObject(int i){return new JSONObject(value);}
}
class JSONObject {
    final String value;
    JSONObject(String value){this.value=value;}
    JSONArray optJSONArray(String k){return new JSONArray(value);}
    int optInt(String k,int d){return value.isEmpty()?-1:0;}
    String optString(String k){return value;}
}
abstract class WebHistoryItem {
    public abstract String getUrl();
    public abstract String getOriginalUrl();
    public abstract String getTitle();
    public abstract Bitmap getFavicon();
}
abstract class WebBackForwardList {
    public abstract WebHistoryItem getCurrentItem();
    public abstract int getCurrentIndex();
    public abstract WebHistoryItem getItemAtIndex(int at);
    public abstract int getSize();
}
""" + source[source.index("final class PageHistory"):] + """
class Test {
    public static void main(String[] args) {
        PageHistory a=PageHistory.read(new JSONObject("a"));
        WebBackForwardList snapshot=a.clone();
        PageHistory b=PageHistory.read(new JSONObject("b"));
        assert a!=snapshot;
        assert snapshot.getCurrentItem().getUrl().equals("a");
        assert b.getCurrentItem().getTitle().equals("b");
        assert b.getItemAtIndex(-1)==null && b.getItemAtIndex(1)==null;
        assert PageHistory.read(new JSONObject("")).getCurrentItem()==null;
    }
}
""")

    def test_surface(self):
        page = (JAVA / "Page.java").read_text()
        signatures = sorted(" ".join(s.split()) for s in re.findall(
            r"^    public (.*?\([^{}]*?\)) \{", page, re.M))
        self.assertEqual(len(signatures), 56)
        self.assertEqual(hashlib.sha256("\n".join(signatures).encode()).hexdigest(),
                         "993163202b27c4f693874ac76228cebdc5275e9e4997679331b09bbb0d3dee69")
        for cls, methods in [("PageCallbacks", "called receive pixels state failed dialog"),
                             ("Navigation", "loadUrl postUrl loadData content begin command")]:
            path = JAVA / (cls + ".java")
            self.assertTrue(path.is_file(), cls)
            for name in methods.split():
                self.assertRegex(path.read_text(), rf"\b{name}\(")
