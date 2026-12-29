package dev.aether.webview;

import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import android.os.Message;
import android.webkit.DownloadListener;
import android.webkit.ValueCallback;
import android.webkit.WebBackForwardList;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.webkit.WebViewProvider;
import java.util.HashMap;
import java.util.Map;
import java.util.Set;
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

    final WebViewProvider provider = Dispatch.of(WebViewProvider.class, this, NOTHING, true);

    final WebView view;
    final Surface surface;
    private final ViewDelegates delegates;
    final Navigation navigation = new Navigation(this);
    private final PageCallbacks callbacks = new PageCallbacks(this);
    final Fetch fetch = new Fetch(this);
    final Settings settings = new Settings(this::setting);
    private final Handler main = new Handler(Looper.getMainLooper());
    private final Link link;
    private final int number;
    private WebView.FindListener finds;
    /** The last search. What an older one answers is late. */
    private int search;
    private android.webkit.WebViewRenderProcessClient processClient;
    private boolean paused;
    volatile boolean destroyed;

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
        destroyed = true;
        link.send(Kind.CLOSE, number, 0, Link.body());
        link.remove(number);
        fetch.end();
    }

    // What is loaded.

    public void loadUrl(String address) {
        navigation.loadUrl(address);
    }

    public void loadUrl(String address, Map<String, String> headers) {
        navigation.loadUrl(address, headers);
    }

    public void postUrl(String address, byte[] data) {
        navigation.postUrl(address, data);
    }

    public void loadData(String data, String mime, String encoding) {
        navigation.loadData(data, mime, encoding);
    }

    public void loadDataWithBaseURL(String base, String data, String mime, String encoding, String history) {
        navigation.loadDataWithBaseURL(base, data, mime, encoding, history);
    }

    public void evaluateJavaScript(String script, ValueCallback<String> callback) {
        if (destroyed) return;
        JSONObject body = Link.body("script", script);
        if (callback == null) {
            link.send(Kind.EVALUATE, number, 0, body);
            return;
        }
        link.ask(Kind.EVALUATE, number, body, answer -> {
            if (answer != null) main.post(() -> {
                if (!destroyed) callback.onReceiveValue(answer.optString("value", "null"));
            });
        });
    }

    public void stopLoading() {
        navigation.command("stop");
    }

    public void reload() {
        navigation.command("reload");
    }

    public void clearHistory() {
        navigation.command("clearHistory");
    }

    public void clearCache(boolean disk) {
        navigation.command("clearCache");
    }

    public void clearView() {
        loadUrl("about:blank");
    }

    // History and state, as the last message told them.

    public boolean canGoBack() {
        return canGoBackOrForward(-1);
    }

    public boolean canGoForward() {
        return canGoBackOrForward(1);
    }

    public boolean canGoBackOrForward(int steps) {
        int to = callbacks.history.index + steps;
        return to >= 0 && to < callbacks.history.getSize();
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
        return callbacks.history.clone();
    }

    public String getUrl() {
        return navigation.url;
    }

    public String getOriginalUrl() {
        return navigation.original;
    }

    public String getTitle() {
        return callbacks.title;
    }

    public int getProgress() {
        return navigation.progress;
    }

    public int getContentHeight() {
        return callbacks.height;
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
        if (destroyed) return;
        // Only WebKit can attest that pending visual updates have been
        // incorporated. A script result can arrive before the next draw.
        link.ask(Kind.COMMAND, number, Link.body("name", "visualState"), answer -> {
            if (answer == null || !answer.optBoolean("ready")) return;
            main.post(() -> {
                if (!destroyed) callback.onComplete(id);
            });
        });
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
        callbacks.client = value;
        send(Kind.SETTING, Link.body("name", "Client", "value", value != null));
        send(Kind.SETTING, Link.body("name", "Intercept", "value", Fetch.answers(value)));
    }

    public WebViewClient getWebViewClient() {
        WebViewClient current = callbacks.client;
        return current == null ? new WebViewClient() : current;
    }

    public void setWebChromeClient(WebChromeClient value) {
        callbacks.chrome = value;
    }

    public WebChromeClient getWebChromeClient() {
        return callbacks.chrome;
    }

    public void setDownloadListener(DownloadListener value) {
        callbacks.downloads = value;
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
        callbacks.bridge.put(name, object);
        send(Kind.OBJECTS, callbacks.bridge.names());
    }

    public void removeJavascriptInterface(String name) {
        callbacks.bridge.remove(name);
        send(Kind.OBJECTS, callbacks.bridge.names());
    }

    void called(int request, JSONObject question) {
        if (!destroyed) callbacks.called(request, question);
    }

    void receive(int kind, int request, JSONObject body) {
        callbacks.receive(kind, request, body);
    }

    void answer(int request, JSONObject body) {
        if (!destroyed) link.send(Kind.ANSWER, number, request, body);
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
}
