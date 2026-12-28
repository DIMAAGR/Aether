package dev.aether.webview;

import android.content.res.Resources;
import android.net.Uri;
import android.util.Base64;
import android.util.Log;
import android.webkit.MimeTypeMap;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.json.JSONObject;

/**
 * What a page asks for. The app answers first, as `shouldInterceptRequest`,
 * then its files and what listens in the device. The rest is of the network.
 */
final class Fetch {
    private static final int PIECE = 180_000;
    // NSURLErrorFileDoesNotExist, NSURLErrorNoPermissionsToReadFile and NSURLErrorCannotConnectToHost.
    private static final int MISSING = -1100;
    private static final int DENIED = -1102;
    private static final int UNREACHED = -1004;
    /** One question at a time and never in the main thread, as Chromium does. */
    private static final ExecutorService QUESTIONS = Executors.newSingleThreadExecutor(task -> thread(task, "WebViewIntercept"));
    private static final ExecutorService READERS = Executors.newCachedThreadPool(task -> thread(task, "WebViewReader"));

    private final Page page;
    private final Map<Integer, InputStream> open = new ConcurrentHashMap<>();

    Fetch(Page page) {
        this.page = page;
    }

    private static Thread thread(Runnable task, String name) {
        Thread thread = new Thread(task, name);
        thread.setDaemon(true);
        return thread;
    }

    /** Whether the app has something to say about what a page asks. */
    static boolean answers(WebViewClient client) {
        if (client == null) return false;
        try {
            for (Class<?> asked : new Class<?>[] {WebResourceRequest.class, String.class}) {
                if (client.getClass().getMethod("shouldInterceptRequest", WebView.class, asked)
                        .getDeclaringClass() != WebViewClient.class) return true;
            }
        } catch (NoSuchMethodException e) {
            throw new AssertionError(e);
        }
        return false;
    }

    void asked(int request, JSONObject body) {
        int id = body.optInt("id");
        if (body.optBoolean("cancel")) {
            close(open.remove(id));
            page.answer(request, Link.body());
        } else if (body.optBoolean("next")) {
            READERS.execute(() -> page.answer(request, next(id)));
        } else {
            QUESTIONS.execute(() -> {
                WebResourceResponse given =
                        page.getWebViewClient().shouldInterceptRequest(page.view, new Page.Request(body));
                if (given != null) {
                    int status = given.getStatusCode();
                    page.answer(request, head(id, status == 0 ? 200 : status, given.getMimeType(), given.getEncoding(),
                            given.getResponseHeaders(), given.getData()));
                } else {
                    READERS.execute(() -> page.answer(request, own(id, body)));
                }
            });
        }
    }

    void end() {
        for (Integer id : open.keySet()) close(open.remove(id));
    }

    private static void close(InputStream stream) {
        if (stream == null) return;
        try {
            stream.close();
        } catch (IOException e) {
            Log.w(Factory.TAG, "a stream of the app did not close", e);
        }
    }

    private JSONObject head(int id, int status, String mime, String charset, Map<String, String> headers,
            InputStream data) {
        open.put(id, data == null ? new ByteArrayInputStream(new byte[0]) : data);
        return Link.body("status", status, "mime", mime == null ? "" : mime, "charset", charset == null ? "" : charset,
                "headers", new JSONObject(headers == null ? new HashMap<>() : headers));
    }

    private JSONObject next(int id) {
        InputStream stream = open.get(id);
        if (stream == null) return Link.body("end", true);
        byte[] bytes = new byte[PIECE];
        try {
            int size = stream.read(bytes);
            if (size < 0) close(open.remove(id));
            return Link.body("data", size <= 0 ? "" : Base64.encodeToString(bytes, 0, size, Base64.NO_WRAP),
                    "end", size < 0);
        } catch (IOException e) {
            Log.w(Factory.TAG, "a stream of the app ended early", e);
            close(open.remove(id));
            return Link.body("data", "", "end", true);
        }
    }

    private JSONObject own(int id, JSONObject body) {
        Uri address = Uri.parse(body.optString("url"));
        String scheme = address.getScheme() == null ? "" : address.getScheme().toLowerCase(Locale.ROOT);
        try {
            switch (scheme) {
                case "file": return file(id, address);
                case "content": {
                    if (!page.settings.getAllowContentAccess()) return Link.body("error", DENIED);
                    android.content.ContentResolver resolver = page.view.getContext().getContentResolver();
                    InputStream stream = resolver.openInputStream(address);
                    return head(id, 200, resolver.getType(address), null, null, stream);
                }
                default: return body.optBoolean("device") ? device(id, body) : Link.body("network", true);
            }
        } catch (FileNotFoundException | Resources.NotFoundException e) {
            return Link.body("error", MISSING);
        } catch (IOException e) {
            Log.w(Factory.TAG, "nothing answered a page", e);
            return Link.body("error", "file".equals(scheme) ? MISSING : UNREACHED);
        } catch (SecurityException e) {
            return Link.body("error", DENIED);
        }
    }

    private JSONObject file(int id, Uri address) throws IOException {
        String path = address.getPath() == null ? "" : address.getPath();
        List<String> parts = address.getPathSegments();
        InputStream stream;
        if (path.startsWith("/android_asset/")) {
            stream = page.view.getContext().getAssets().open(path.substring("/android_asset/".length()));
        } else if (path.startsWith("/android_res/") && parts.size() == 3) {
            Resources resources = page.view.getResources();
            String name = parts.get(2);
            int dot = name.indexOf('.');
            int found = resources.getIdentifier(dot < 0 ? name : name.substring(0, dot), parts.get(1),
                    page.view.getContext().getPackageName());
            stream = resources.openRawResource(found);
        } else if (!page.settings.getAllowFileAccess()) {
            return Link.body("error", DENIED);
        } else {
            stream = new FileInputStream(new File(path));
        }
        return head(id, 200, mime(path), null, null, stream);
    }

    private static String mime(String path) {
        String end = path.substring(path.lastIndexOf('.') + 1).toLowerCase(Locale.ROOT);
        if (end.equals("js") || end.equals("mjs")) return "text/javascript";
        String known = MimeTypeMap.getSingleton().getMimeTypeFromExtension(end);
        return known == null ? "" : known;
    }

    /** What listens in 127.0.0.1 of the device: the app itself, as a rule. */
    private JSONObject device(int id, JSONObject body) throws IOException {
        HttpURLConnection connection = (HttpURLConnection) new URL(body.optString("url")).openConnection();
        connection.setRequestMethod(body.optString("method", "GET"));
        connection.setUseCaches(false);
        JSONObject sent = body.optJSONObject("headers");
        if (sent != null) {
            for (Iterator<String> names = sent.keys(); names.hasNext(); ) {
                String name = names.next();
                connection.setRequestProperty(name, sent.optString(name));
            }
        }
        if (body.has("post")) {
            byte[] bytes = Base64.decode(body.optString("post"), Base64.DEFAULT);
            connection.setDoOutput(true);
            connection.setFixedLengthStreamingMode(bytes.length);
            connection.getOutputStream().write(bytes);
        }
        int status = connection.getResponseCode();
        InputStream stream = connection.getErrorStream();
        if (stream == null) stream = connection.getInputStream();
        Map<String, String> headers = new HashMap<>();
        for (Map.Entry<String, List<String>> field : connection.getHeaderFields().entrySet()) {
            String name = field.getKey();
            if (name != null && !name.equalsIgnoreCase("Transfer-Encoding") && !name.equalsIgnoreCase("Connection")) {
                headers.put(name, String.join(", ", field.getValue()));
            }
        }
        String kind = connection.getContentType();
        return head(id, status, kind, null, headers, stream);
    }
}
