package dev.aether.webview;

import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.webkit.CookieManager;
import android.webkit.GeolocationPermissions;
import android.webkit.ValueCallback;
import android.webkit.WebStorage;
import android.webkit.WebView;
import android.webkit.WebViewDatabase;
import android.webkit.WebViewFactoryProvider;
import android.webkit.WebViewProvider;
import java.util.List;
import java.util.Set;

/** What {@code WebViewFactory} asks of the provider of a process. */
public final class Factory {
    static final String TAG = "AetherWebView";

    private final CookieManager cookies = new Cookies();
    private final WebStorage storage = new WebStorage();
    private final GeolocationPermissions geolocation = new GeolocationPermissions();
    private WebViewDatabase database;
    private final WebViewFactoryProvider.Statics statics = Dispatch.of(
            WebViewFactoryProvider.Statics.class, new Shared(),
            Set.of("freeMemoryForTests", "enableSlowWholeDocumentDraw"), true);

    private Factory() {}

    public static WebViewFactoryProvider create() {
        return Dispatch.of(WebViewFactoryProvider.class, new Factory(), Set.of(), true);
    }

    /** The engine is the one of Safari, and pages are told so after the device. */
    static String userAgent() {
        return "Mozilla/5.0 (Linux; Android " + Build.VERSION.RELEASE + "; " + Build.MODEL
                + "; wv) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/4.0 Mobile Safari/605.1.15";
    }

    public WebViewFactoryProvider.Statics getStatics() {
        return statics;
    }

    public WebViewProvider createWebView(WebView view, Object access) {
        return new Page(view, access).provider;
    }

    public CookieManager getCookieManager() {
        return cookies;
    }

    public WebStorage getWebStorage() {
        return storage;
    }

    public GeolocationPermissions getGeolocationPermissions() {
        return geolocation;
    }

    public synchronized WebViewDatabase getWebViewDatabase(Context context) {
        if (database == null) database = new Nothing();
        return database;
    }

    public ClassLoader getWebViewClassLoader() {
        return Factory.class.getClassLoader();
    }

    public static final class Shared {
        public String getDefaultUserAgent(Context context) {
            return userAgent();
        }

        public void setWebContentsDebuggingEnabled(boolean enable) {
            if (enable) android.util.Log.w(TAG, "pages cannot be debugged from an app");
        }

        public void clearClientCertPreferences(Runnable done) {
            if (done != null) done.run();
        }

        public Uri[] parseFileChooserResult(int result, Intent intent) {
            if (result != android.app.Activity.RESULT_OK || intent == null || intent.getData() == null) {
                return null;
            }
            return new Uri[] {intent.getData()};
        }

        /** There is no Safe Browsing here, and the answer says so. */
        public void initSafeBrowsing(Context context, ValueCallback<Boolean> callback) {
            if (callback != null) callback.onReceiveValue(false);
        }

        public void setSafeBrowsingWhitelist(List<String> hosts, ValueCallback<Boolean> callback) {
            if (callback != null) callback.onReceiveValue(false);
        }

        public Uri getSafeBrowsingPrivacyPolicyUrl() {
            return Uri.EMPTY;
        }
    }

    /** Nothing that a person types in a page is kept. */
    private static final class Nothing extends WebViewDatabase {
        @Override
        public boolean hasUsernamePassword() {
            return false;
        }

        @Override
        public void clearUsernamePassword() {}

        @Override
        public boolean hasHttpAuthUsernamePassword() {
            return false;
        }

        @Override
        public void clearHttpAuthUsernamePassword() {}

        @Override
        public void setHttpAuthUsernamePassword(String host, String realm, String name, String secret) {}

        @Override
        public String[] getHttpAuthUsernamePassword(String host, String realm) {
            return null;
        }

        @Override
        public boolean hasFormData() {
            return false;
        }

        @Override
        public void clearFormData() {}
    }
}
