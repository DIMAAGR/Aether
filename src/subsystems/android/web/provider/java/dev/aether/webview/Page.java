package dev.aether.webview;

import android.graphics.Bitmap;
import android.net.Uri;
import android.net.http.SslCertificate;
import android.os.Bundle;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.os.Message;
import android.util.Base64;
import android.util.Log;
import android.view.View;
import android.webkit.DownloadListener;
import android.webkit.JsPromptResult;
import android.webkit.JsResult;
import android.webkit.ValueCallback;
import android.webkit.WebBackForwardList;
import android.webkit.WebChromeClient;
import android.webkit.WebHistoryItem;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.webkit.WebViewProvider;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.json.JSONArray;
import org.json.JSONObject;

/** One {@code WebView}. The page itself is in the window of the Mac. */
public final class Page {
    /** Calls that ask for nothing that exists here, as r1 allows. */
    private static final Set<String> NOTHING = Set.of(
            "setHorizontalScrollbarOverlay", "setVerticalScrollbarOverlay",
            "overlayHorizontalScrollbar", "overlayVerticalScrollbar", "getVisibleTitleHeight",
            "setCertificate", "savePassword", "setHttpAuthUsernamePassword",
            "getHttpAuthUsernamePassword", "setNetworkAvailable", "saveState", "savePicture",
            "restorePicture", "restoreState", "isPrivateBrowsingEnabled", "setInitialScale",
            "invokeZoomPicker", "getFavicon", "getTouchIconUrl", "pauseTimers", "resumeTimers",
            "freeMemory", "clearFormData", "clearSslPreferences",
            "getWebViewRenderProcess", "setPictureListener", "setMapTrackballToArrowKeys",
            "getZoomControls", "canZoomIn", "canZoomOut", "zoomBy", "zoomIn", "zoomOut",
            "dumpViewHierarchyWithProperties", "findHierarchyView", "setRendererPriorityPolicy",
            "getRendererPriorityWaivedWhenNotVisible", "setTextClassifier",
            "getCertificate");

    private static Handler javaBridge;

    final WebViewProvider provider = Dispatch.of(WebViewProvider.class, this, NOTHING, true);

    final WebView view;
    private final Surface surface;
    private final ViewDelegates delegates;
    private final Bridge bridge = new Bridge();
    final Fetch fetch = new Fetch(this);
    final Settings settings = new Settings(this::setting);
    private final Handler main = new Handler(Looper.getMainLooper());
    private final Link link;
    private final int number;
    private volatile WebViewClient client;
    private WebChromeClient chrome;
    private DownloadListener downloads;
    private WebView.FindListener finds;
    /** The last search. What an older one answers is late. */
    private int search;
    private android.webkit.WebViewRenderProcessClient processClient;
    private History history = new History(new ArrayList<>(), -1);
    private String url;
    private String original;
    private String title;
    private int progress = 100;
    private int height;
    private boolean paused;
    private boolean destroyed;

    private static final class ViewDelegates {
        final WebViewProvider.ViewDelegate view;
        final WebViewProvider.ScrollDelegate scroll;

        ViewDelegates(Surface surface) {
            view = Dispatch.of(WebViewProvider.ViewDelegate.class, surface, Surface.NOTHING, false);
            scroll = Dispatch.of(WebViewProvider.ScrollDelegate.class, surface, Surface.NOTHING, false);
        }
    }

    Page(WebView view, Object access) {
        this.view = view;
        link = Link.get();
        number = link.add(this);
        // The constructor of the view already asks for these.
        surface = new Surface(view, access, this);
        delegates = new ViewDelegates(surface);
    }

    public WebViewProvider.ViewDelegate getViewDelegate() {
        return delegates.view;
    }

    public WebViewProvider.ScrollDelegate getScrollDelegate() {
        return delegates.scroll;
    }

    public void init(Map<String, Object> objects, boolean privateBrowsing) {
        view.setWillNotDraw(false);
        // Android would darken the whole page when a key gives it the focus.
        view.setDefaultFocusHighlightEnabled(false);
        send(Kind.OPEN, Link.body("density", view.getResources().getDisplayMetrics().density,
                "agent", settings.getUserAgentString()));
        if (objects != null) {
            for (Map.Entry<String, Object> entry : objects.entrySet()) {
                addJavascriptInterface(entry.getValue(), entry.getKey());
            }
        }
    }

    void send(int kind, JSONObject body) {
        if (!destroyed) link.send(kind, number, 0, body);
    }

    private void setting(String name, Object value) {
        send(Kind.SETTING, Link.body("name", name, "value", value));
    }

    public WebSettings getSettings() {
        return settings;
    }

    public void destroy() {
        if (destroyed) return;
        send(Kind.CLOSE, Link.body());
        destroyed = true;
        link.remove(number);
        fetch.end();
    }

    // What is loaded.

    public void loadUrl(String address) {
        loadUrl(address, null);
    }

    public void loadUrl(String address, Map<String, String> headers) {
        if (address == null) return;
        if (address.regionMatches(true, 0, "javascript:", 0, 11)) {
            evaluateJavaScript(Uri.decode(address.substring(11)), null);
            return;
        }
        begin(address);
        send(Kind.LOAD, Link.body("url", address,
                "headers", headers == null ? new JSONObject() : new JSONObject(headers)));
    }

    public void postUrl(String address, byte[] data) {
        begin(address);
        send(Kind.LOAD, Link.body("url", address, "headers", new JSONObject(),
                "post", Base64.encodeToString(data == null ? new byte[0] : data, Base64.NO_WRAP)));
    }

    public void loadData(String data, String mime, String encoding) {
        String text = data == null ? "" : data;
        byte[] bytes = "base64".equalsIgnoreCase(encoding)
                ? Base64.decode(text, Base64.DEFAULT)
                : Uri.decode(text).getBytes(StandardCharsets.UTF_8);
        content(null, bytes, mime, "UTF-8");
    }

    public void loadDataWithBaseURL(String base, String data, String mime, String encoding, String history) {
        content(base, (data == null ? "" : data).getBytes(StandardCharsets.UTF_8), mime, "UTF-8");
    }

    private void content(String base, byte[] bytes, String mime, String charset) {
        String kind = mime == null || mime.isEmpty() ? "text/html" : mime;
        int extra = kind.indexOf(';');
        begin(base == null ? "about:blank" : base);
        send(Kind.LOAD, Link.body("base", base == null ? "about:blank" : base,
                "mime", extra < 0 ? kind : kind.substring(0, extra).trim(), "charset", charset,
                "data", Base64.encodeToString(bytes, Base64.NO_WRAP)));
    }

    private void begin(String address) {
        original = address;
        url = address;
        progress = 0;
    }

    public void evaluateJavaScript(String script, ValueCallback<String> callback) {
        if (destroyed) return;
        JSONObject body = Link.body("script", script);
        if (callback == null) {
            link.send(Kind.EVALUATE, number, 0, body);
            return;
        }
        link.ask(Kind.EVALUATE, number, body, answer -> {
            if (answer != null) main.post(() -> callback.onReceiveValue(answer.optString("value", "null")));
        });
    }

    public void stopLoading() {
        command("stop");
    }

    public void reload() {
        command("reload");
    }

    public void clearHistory() {
        command("clearHistory");
    }

    public void clearCache(boolean disk) {
        command("clearCache");
    }

    public void clearView() {
        loadUrl("about:blank");
    }

    private void command(String name) {
        send(Kind.COMMAND, Link.body("name", name));
    }

    // History and state, as the last message told them.

    public boolean canGoBack() {
        return canGoBackOrForward(-1);
    }

    public boolean canGoForward() {
        return canGoBackOrForward(1);
    }

    public boolean canGoBackOrForward(int steps) {
        int to = history.index + steps;
        return to >= 0 && to < history.items.size();
    }

    public void goBack() {
        goBackOrForward(-1);
    }

    public void goForward() {
        goBackOrForward(1);
    }

    public void goBackOrForward(int steps) {
        if (canGoBackOrForward(steps)) send(Kind.MOVE, Link.body("steps", steps));
    }

    public WebBackForwardList copyBackForwardList() {
        return history.clone();
    }

    public String getUrl() {
        return url;
    }

    public String getOriginalUrl() {
        return original;
    }

    public String getTitle() {
        return title;
    }

    public int getProgress() {
        return progress;
    }

    public int getContentHeight() {
        return height;
    }

    public int getContentWidth() {
        return Math.round(view.getWidth() / getScale());
    }

    public float getScale() {
        return view.getResources().getDisplayMetrics().density;
    }

    public void onPause() {
        paused = true;
    }

    public void onResume() {
        paused = false;
    }

    public boolean isPaused() {
        return paused;
    }

    public boolean pageUp(boolean top) {
        evaluateJavaScript(top ? "scrollTo(0,0)" : "scrollBy(0,-innerHeight/2)", null);
        return true;
    }

    public boolean pageDown(boolean bottom) {
        evaluateJavaScript(bottom ? "scrollTo(0,document.documentElement.scrollHeight)"
                : "scrollBy(0,innerHeight/2)", null);
        return true;
    }

    public void flingScroll(int x, int y) {}

    // Search in the page.

    public void setFindListener(WebView.FindListener value) {
        finds = value;
    }

    public void findAllAsync(String text) {
        find(Link.body("text", text == null ? "" : text));
    }

    /** Chromium answers this one, long deprecated, in the listener too. */
    public int findAll(String text) {
        findAllAsync(text);
        return 0;
    }

    public void findNext(boolean forward) {
        find(Link.body("forward", forward));
    }

    public void clearMatches() {
        search++;
        send(Kind.FIND, Link.body("clear", true));
    }

    public void notifyFindDialogDismissed() {
        clearMatches();
    }

    private void find(JSONObject body) {
        if (destroyed) return;
        int mine = ++search;
        link.ask(Kind.FIND, number, body, answer -> {
            if (answer == null) return;
            main.post(() -> {
                if (destroyed || mine != search || finds == null) return;
                finds.onFindResultReceived(answer.optInt("active"), answer.optInt("total"), true);
            });
        });
    }

    public void insertVisualStateCallback(long id, WebView.VisualStateCallback callback) {
        evaluateJavaScript("0", ignored -> callback.onComplete(id));
    }

    public void documentHasImages(Message answer) {
        evaluateJavaScript("document.images.length>0", found -> {
            answer.arg1 = "true".equals(found) ? 1 : 0;
            answer.sendToTarget();
        });
    }

    public WebView.HitTestResult getHitTestResult() {
        try {
            return WebView.HitTestResult.class.getConstructor().newInstance();
        } catch (ReflectiveOperationException e) {
            return null;
        }
    }

    public int getRendererRequestedPriority() {
        return WebView.RENDERER_PRIORITY_IMPORTANT;
    }

    public android.view.textclassifier.TextClassifier getTextClassifier() {
        return android.view.textclassifier.TextClassifier.NO_OP;
    }

    // The app's side.

    public void setWebViewClient(WebViewClient value) {
        client = value;
        send(Kind.SETTING, Link.body("name", "Client", "value", value != null));
        send(Kind.SETTING, Link.body("name", "Intercept", "value", Fetch.answers(value)));
    }

    public WebViewClient getWebViewClient() {
        return client == null ? new WebViewClient() : client;
    }

    public void setWebChromeClient(WebChromeClient value) {
        chrome = value;
    }

    public WebChromeClient getWebChromeClient() {
        return chrome;
    }

    public void setDownloadListener(DownloadListener value) {
        downloads = value;
    }

    public void setWebViewRenderProcessClient(java.util.concurrent.Executor executor,
            android.webkit.WebViewRenderProcessClient value) {
        processClient = value;
    }

    public android.webkit.WebViewRenderProcessClient getWebViewRenderProcessClient() {
        return processClient;
    }

    public void addJavascriptInterface(Object object, String name) {
        if (object == null || name == null) return;
        bridge.put(name, object);
        send(Kind.OBJECTS, bridge.names());
    }

    public void removeJavascriptInterface(String name) {
        bridge.remove(name);
        send(Kind.OBJECTS, bridge.names());
    }

    // What the page says.

    /** The page waits, so the app answers in a thread that nothing else holds. */
    void called(int request, JSONObject question) {
        synchronized (Page.class) {
            if (javaBridge == null) {
                HandlerThread thread = new HandlerThread("JavaBridge");
                thread.start();
                javaBridge = new Handler(thread.getLooper());
            }
        }
        javaBridge.post(() -> link.send(Kind.ANSWER, number, request, bridge.call(question)));
    }

    void answer(int request, JSONObject body) {
        if (!destroyed) link.send(Kind.ANSWER, number, request, body);
    }

    void receive(int kind, int request, JSONObject body) {
        if (destroyed) return;
        String address = body.optString("url", "");
        switch (kind) {
            case Kind.STARTED:
                url = address;
                if (client != null) client.onPageStarted(view, address, null);
                break;
            case Kind.COMMITTED:
                if (client != null) client.onPageCommitVisible(view, address);
                break;
            case Kind.FINISHED:
                if (client != null) client.onPageFinished(view, address);
                break;
            case Kind.STATE:
                state(body);
                break;
            case Kind.SCROLLED:
                height = body.optInt("height", height);
                surface.content(pixels(body, "width"), pixels(body, "height"));
                surface.scrolled(pixels(body, "x"), pixels(body, "y"));
                break;
            case Kind.FAILED:
                failed(body);
                break;
            case Kind.HTTP_ERROR:
                if (client != null) {
                    int status = body.optInt("status");
                    if (status < 400 || status > 599) break;
                    client.onReceivedHttpError(view, new Request(body), new WebResourceResponse(
                            body.optString("mime"), null, status, "HTTP " + status, new HashMap<>(), null));
                }
                break;
            case Kind.NAVIGATE: {
                boolean taken = client != null && client.shouldOverrideUrlLoading(view, new Request(body));
                answer(request, Link.body("override", taken));
                break;
            }
            case Kind.DIALOG:
                dialog(request, body);
                break;
            case Kind.DOWNLOAD:
                if (downloads != null) {
                    downloads.onDownloadStart(address, settings.getUserAgentString(),
                            body.optString("disposition"), body.optString("mime"), body.optLong("length", -1));
                } else {
                    Log.w(Factory.TAG, "a download that the app does not take");
                }
                break;
            default:
                Log.w(Factory.TAG, "message of kind " + kind + " ignored");
        }
    }

    private int pixels(JSONObject body, String name) {
        return (int) Math.round(body.optDouble(name, 0) * getScale());
    }

    private void state(JSONObject body) {
        JSONArray list = body.optJSONArray("history");
        List<Item> items = new ArrayList<>();
        for (int i = 0; list != null && i < list.length(); i++) {
            JSONObject one = list.optJSONObject(i);
            if (one != null) items.add(new Item(one.optString("url"), one.optString("title")));
        }
        int before = history.index;
        String previous = url;
        history = new History(items, body.optInt("index", -1));
        url = body.optString("url", url);
        String name = body.optString("title", "");
        int done = body.optInt("progress", progress);
        height = body.optInt("height", height);
        if (done != progress) {
            progress = done;
            if (chrome != null) chrome.onProgressChanged(view, done);
        }
        if (!name.isEmpty() && !name.equals(title)) {
            title = name;
            if (chrome != null) chrome.onReceivedTitle(view, name);
        }
        if (client != null && (before != history.index || !java.util.Objects.equals(previous, url))) {
            client.doUpdateVisitedHistory(view, url, body.optBoolean("reload"));
        }
    }

    private void failed(JSONObject body) {
        if (client == null) return;
        int code = body.optInt("code", WebViewClient.ERROR_UNKNOWN);
        String words = body.optString("description");
        client.onReceivedError(view, new Request(body), new WebResourceError() {
            @Override
            public int getErrorCode() {
                return code;
            }

            @Override
            public CharSequence getDescription() {
                return words;
            }
        });
    }

    /** An app that does not take it leaves the dialog to the Mac. */
    private void dialog(int request, JSONObject body) {
        if (chrome == null) {
            answer(request, Link.body("result", false));
            return;
        }
        String address = body.optString("url");
        String words = body.optString("message");
        boolean taken;
        switch (body.optString("type")) {
            case "alert":
                taken = chrome.onJsAlert(view, address, words, new JsResult(r ->
                        answer(request, Link.body("result", r.getResult()))));
                break;
            case "confirm":
                taken = chrome.onJsConfirm(view, address, words, new JsResult(r ->
                        answer(request, Link.body("result", r.getResult()))));
                break;
            default:
                taken = chrome.onJsPrompt(view, address, words, body.optString("value"),
                        new JsPromptResult(r -> {
                            String text = ((JsPromptResult) r).getStringResult();
                            answer(request, Link.body("result", r.getResult(), "text", text == null ? "" : text));
                        }));
        }
        if (!taken) answer(request, Link.body("show", true));
    }

    static final class Request implements WebResourceRequest {
        private final JSONObject body;

        Request(JSONObject body) {
            this.body = body;
        }

        @Override
        public Uri getUrl() {
            return Uri.parse(body.optString("url"));
        }

        @Override
        public boolean isForMainFrame() {
            return body.optBoolean("main", true);
        }

        @Override
        public boolean isRedirect() {
            return body.optBoolean("redirect");
        }

        @Override
        public boolean hasGesture() {
            return body.optBoolean("gesture");
        }

        @Override
        public String getMethod() {
            return body.optString("method", "GET");
        }

        @Override
        public Map<String, String> getRequestHeaders() {
            Map<String, String> headers = new HashMap<>();
            JSONObject sent = body.optJSONObject("headers");
            if (sent != null) {
                for (java.util.Iterator<String> names = sent.keys(); names.hasNext(); ) {
                    String name = names.next();
                    headers.put(name, sent.optString(name));
                }
            }
            return headers;
        }
    }

    private static final class Item extends WebHistoryItem {
        private final String url;
        private final String title;

        Item(String url, String title) {
            this.url = url;
            this.title = title;
        }

        @Override
        public String getUrl() {
            return url;
        }

        @Override
        public String getOriginalUrl() {
            return url;
        }

        @Override
        public String getTitle() {
            return title;
        }

        @Override
        public Bitmap getFavicon() {
            return null;
        }

        @Override
        protected WebHistoryItem clone() {
            return new Item(url, title);
        }
    }

    private static final class History extends WebBackForwardList {
        final transient List<Item> items;
        final int index;

        History(List<Item> items, int index) {
            this.items = items;
            this.index = index;
        }

        @Override
        public WebHistoryItem getCurrentItem() {
            return getItemAtIndex(index);
        }

        @Override
        public int getCurrentIndex() {
            return index;
        }

        @Override
        public WebHistoryItem getItemAtIndex(int at) {
            return at < 0 || at >= items.size() ? null : items.get(at);
        }

        @Override
        public int getSize() {
            return items.size();
        }

        @Override
        protected WebBackForwardList clone() {
            return new History(new ArrayList<>(items), index);
        }
    }
}
