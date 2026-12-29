package dev.aether.webview;

import android.net.Uri;
import android.util.Base64;
import java.nio.charset.StandardCharsets;
import java.util.Map;
import org.json.JSONObject;

/** Normalize a load once, then publish the provisional state before sending it.
 * The application can inspect the URL before WebKit sends its first event. */
final class Navigation {
    private final Page page;
    String original;
    String url;
    int progress;

    Navigation(Page page) {
        this.page = page;
    }

    void loadUrl(String address) {
        loadUrl(address, null);
    }

    void loadUrl(String address, Map<String, String> headers) {
        if (address == null) return;
        if (address.regionMatches(true, 0, "javascript:", 0, 11)) {
            page.evaluateJavaScript(Uri.decode(address.substring(11)), null);
            return;
        }
        begin(address);
        page.send(Kind.LOAD, Link.body("url", address,
                "headers", headers == null ? new JSONObject() : new JSONObject(headers)));
    }

    void postUrl(String address, byte[] data) {
        begin(address);
        page.send(Kind.LOAD, Link.body("url", address, "headers", new JSONObject(),
                "post", Base64.encodeToString(data == null ? new byte[0] : data, Base64.NO_WRAP)));
    }

    void loadData(String data, String mime, String encoding) {
        String text = data == null ? "" : data;
        byte[] bytes = "base64".equalsIgnoreCase(encoding)
                ? Base64.decode(text, Base64.DEFAULT)
                : Uri.decode(text).getBytes(StandardCharsets.UTF_8);
        content(null, bytes, mime, "UTF-8");
    }

    void loadDataWithBaseURL(String base, String data, String mime, String encoding, String history) {
        content(base, (data == null ? "" : data).getBytes(StandardCharsets.UTF_8), mime, "UTF-8");
    }

    private void content(String base, byte[] bytes, String mime, String charset) {
        String kind = mime == null || mime.isEmpty() ? "text/html" : mime;
        int extra = kind.indexOf(';');
        if (base == null) base = "about:blank";
        begin(base);
        page.send(Kind.LOAD, Link.body("base", base,
                "mime", extra < 0 ? kind : kind.substring(0, extra).trim(), "charset", charset,
                "data", Base64.encodeToString(bytes, Base64.NO_WRAP)));
    }

    private void begin(String address) {
        original = address;
        url = address;
        progress = 0;
    }

    void command(String name) {
        page.send(Kind.COMMAND, Link.body("name", name));
    }
}
