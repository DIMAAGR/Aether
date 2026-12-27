package dev.aether.webview;

import android.os.Handler;
import android.os.Looper;
import android.webkit.CookieManager;
import android.webkit.ValueCallback;
import android.webkit.WebView;
import java.util.concurrent.CompletableFuture;
import java.util.function.Consumer;
import org.json.JSONObject;

/** The cookies of the pages of this app. They last as long as its window. */
final class Cookies extends CookieManager {
    private volatile boolean accept = true;

    private static JSONObject wait(int kind, JSONObject body) {
        CompletableFuture<JSONObject> answer = new CompletableFuture<>();
        Link.get().ask(kind, 0, body, answer::complete);
        return answer.join();
    }

    private static void later(int kind, JSONObject body, ValueCallback<Boolean> callback) {
        Looper looper = Looper.myLooper();
        if (callback != null && looper == null) {
            throw new IllegalStateException("a callback needs a thread with a Looper");
        }
        Handler handler = callback == null ? null : new Handler(looper);
        Consumer<JSONObject> tell = body1 -> {
            boolean done = body1 != null && body1.optBoolean("done");
            if (handler != null) handler.post(() -> callback.onReceiveValue(done));
        };
        Link.get().ask(kind, 0, body, tell);
    }

    @Override
    public void setAcceptCookie(boolean value) {
        accept = value;
        if (!value) android.util.Log.w(Factory.TAG, "pages still keep cookies while the window is open");
    }

    @Override
    public boolean acceptCookie() {
        return accept;
    }

    @Override
    public void setAcceptThirdPartyCookies(WebView view, boolean value) {
        // WebKit decides, and refuses the ones that follow the user.
    }

    @Override
    public boolean acceptThirdPartyCookies(WebView view) {
        return false;
    }

    @Override
    public void setCookie(String url, String value) {
        wait(Kind.SET_COOKIE, Link.body("url", url, "value", value));
    }

    @Override
    public void setCookie(String url, String value, ValueCallback<Boolean> callback) {
        later(Kind.SET_COOKIE, Link.body("url", url, "value", value), callback);
    }

    @Override
    public String getCookie(String url) {
        JSONObject answer = wait(Kind.GET_COOKIE, Link.body("url", url));
        String found = answer == null ? "" : answer.optString("value");
        return found.isEmpty() ? null : found;
    }

    @Override
    public void removeSessionCookie() {
        removeSessionCookies(null);
    }

    @Override
    public void removeSessionCookies(ValueCallback<Boolean> callback) {
        later(Kind.CLEAR_COOKIES, Link.body("session", true), callback);
    }

    @Override
    public void removeAllCookie() {
        removeAllCookies(null);
    }

    @Override
    public void removeAllCookies(ValueCallback<Boolean> callback) {
        later(Kind.CLEAR_COOKIES, Link.body("session", false), callback);
    }

    @Override
    public boolean hasCookies() {
        JSONObject answer = wait(Kind.GET_COOKIE, Link.body());
        return answer != null && answer.optBoolean("any");
    }

    @Override
    public void removeExpiredCookie() {}

    @Override
    public void flush() {}
}
