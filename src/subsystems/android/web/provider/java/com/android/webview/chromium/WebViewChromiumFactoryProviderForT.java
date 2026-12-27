package com.android.webview.chromium;

import android.webkit.WebViewDelegate;
import android.webkit.WebViewFactoryProvider;
import dev.aether.webview.Factory;

/** The name that {@code WebViewFactory} of Android 15 looks up. Nothing here is Chromium. */
public final class WebViewChromiumFactoryProviderForT {
    private WebViewChromiumFactoryProviderForT() {}

    public static WebViewFactoryProvider create(WebViewDelegate delegate) {
        return Factory.create();
    }
}
