package dev.aether.webview;

import android.os.Handler;
import android.os.HandlerThread;
import android.util.Log;
import android.webkit.DownloadListener;
import android.webkit.JsPromptResult;
import android.webkit.JsResult;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceResponse;
import android.webkit.WebViewClient;
import java.util.HashMap;
import org.json.JSONObject;

/** Receives UI events on the main thread. Only app JavaScript calls are
 * dispatched on the shared JavaBridge thread. */
final class PageCallbacks {
    private static Handler javaBridge;
    private final Page page;
    final Bridge bridge = new Bridge();
    volatile WebViewClient client;
    WebChromeClient chrome;
    DownloadListener downloads;
    PageHistory history = PageHistory.empty();
    String title;
    int height;

    PageCallbacks(Page page) {
        this.page = page;
    }

    /** The page waits, so the app answers in a thread that nothing else holds. */
    void called(int request, JSONObject question) {
        synchronized (PageCallbacks.class) {
            if (javaBridge == null) {
                HandlerThread thread = new HandlerThread("JavaBridge");
                thread.start();
                javaBridge = new Handler(thread.getLooper());
            }
        }
        // The Binder callback may have queued this just before destroy().
        javaBridge.post(() -> {
            if (!page.destroyed) page.answer(request, bridge.call(question));
        });
    }

    void receive(int kind, int request, JSONObject body) {
        if (page.destroyed) return;
        String address = body.optString("url", "");
        switch (kind) {
            case Kind.STARTED:
                page.navigation.url = address;
                if (client != null) client.onPageStarted(page.view, address, null);
                break;
            case Kind.COMMITTED:
                if (client != null) client.onPageCommitVisible(page.view, address);
                break;
            case Kind.FINISHED:
                if (client != null) client.onPageFinished(page.view, address);
                break;
            case Kind.STATE:
                state(body);
                break;
            case Kind.SCROLLED:
                height = body.optInt("height", height);
                page.surface.content(pixels(body, "width"), pixels(body, "height"));
                page.surface.scrolled(pixels(body, "x"), pixels(body, "y"));
                break;
            case Kind.FAILED:
                failed(body);
                break;
            case Kind.HTTP_ERROR:
                if (client != null) {
                    int status = body.optInt("status");
                    if (status < 400 || status > 599) break;
                    client.onReceivedHttpError(page.view, new Page.Request(body), new WebResourceResponse(
                            body.optString("mime"), null, status, "HTTP " + status, new HashMap<>(), null));
                }
                break;
            case Kind.NAVIGATE: {
                boolean taken = client != null && client.shouldOverrideUrlLoading(page.view, new Page.Request(body));
                page.answer(request, Link.body("override", taken));
                break;
            }
            case Kind.DIALOG:
                dialog(request, body);
                break;
            case Kind.DOWNLOAD:
                if (downloads != null) {
                    downloads.onDownloadStart(address, page.settings.getUserAgentString(),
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
        return (int) Math.round(body.optDouble(name, 0) * page.getScale());
    }

    private void state(JSONObject body) {
        int before = history.index;
        String previous = page.navigation.url;
        history = PageHistory.read(body);
        page.navigation.url = body.optString("url", page.navigation.url);
        String name = body.optString("title", "");
        int done = body.optInt("progress", page.navigation.progress);
        height = body.optInt("height", height);
        if (done != page.navigation.progress) {
            page.navigation.progress = done;
            if (chrome != null) chrome.onProgressChanged(page.view, done);
            if (page.destroyed) return;
        }
        if (!name.isEmpty() && !name.equals(title)) {
            title = name;
            if (chrome != null) chrome.onReceivedTitle(page.view, name);
            if (page.destroyed) return;
        }
        if (client != null && (before != history.index || !java.util.Objects.equals(previous, page.navigation.url))) {
            client.doUpdateVisitedHistory(page.view, page.navigation.url, body.optBoolean("reload"));
        }
    }

    private void failed(JSONObject body) {
        if (client == null) return;
        int code = body.optInt("code", WebViewClient.ERROR_UNKNOWN);
        String words = body.optString("description");
        client.onReceivedError(page.view, new Page.Request(body), new WebResourceError() {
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
            page.answer(request, Link.body("result", false));
            return;
        }
        String address = body.optString("url");
        String words = body.optString("message");
        boolean taken;
        switch (body.optString("type")) {
            case "alert":
                taken = chrome.onJsAlert(page.view, address, words, new JsResult(r ->
                        page.answer(request, Link.body("result", r.getResult()))));
                break;
            case "confirm":
                taken = chrome.onJsConfirm(page.view, address, words, new JsResult(r ->
                        page.answer(request, Link.body("result", r.getResult()))));
                break;
            default:
                taken = chrome.onJsPrompt(page.view, address, words, body.optString("value"),
                        new JsPromptResult(r -> {
                            String text = ((JsPromptResult) r).getStringResult();
                            page.answer(request, Link.body("result", r.getResult(), "text", text == null ? "" : text));
                        }));
        }
        if (!taken) page.answer(request, Link.body("show", true));
    }

}
