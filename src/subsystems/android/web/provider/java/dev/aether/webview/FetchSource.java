package dev.aether.webview;

import android.content.res.Resources;
import android.net.Uri;
import android.util.Base64;
import android.util.Log;
import android.webkit.MimeTypeMap;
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
import org.json.JSONObject;

/** A resolved header and, only for a local response, the stream that goes
 * with it. This class has no access to the registry of live requests. */
final class FetchSource {
    // NSURLErrorFileDoesNotExist, NSURLErrorNoPermissionsToReadFile and NSURLErrorCannotConnectToHost.
    private static final int MISSING = -1100;
    private static final int DENIED = -1102;
    private static final int UNREACHED = -1004;

    final JSONObject header;
    final InputStream stream;

    private FetchSource(JSONObject header, InputStream stream) {
        this.header = header;
        this.stream = stream;
    }

    static FetchSource head(int status, String mime, String charset, Map<String, String> headers, InputStream data) {
        return new FetchSource(Link.body("status", status, "mime", mime == null ? "" : mime,
                "charset", charset == null ? "" : charset, "headers", new JSONObject(headers == null ? Map.of() : headers)),
                data == null ? new ByteArrayInputStream(new byte[0]) : data);
    }

    private static FetchSource error(int code) {
        return new FetchSource(Link.body("error", code), null);
    }

    static FetchSource own(Page page, JSONObject body) {
        Uri address = Uri.parse(body.optString("url"));
        String scheme = address.getScheme();
        scheme = scheme == null ? "" : scheme.toLowerCase(Locale.ROOT);
        try {
            switch (scheme) {
                case "file": return file(page, address);
                case "content": {
                    if (!page.settings.getAllowContentAccess()) return error(DENIED);
                    android.content.ContentResolver resolver = page.view.getContext().getContentResolver();
                    InputStream stream = resolver.openInputStream(address);
                    try {
                        return head(200, resolver.getType(address), null, null, stream);
                    } catch (RuntimeException e) {
                        // Metadata can be denied after the resolver opened the descriptor.
                        Fetch.close(stream);
                        throw e;
                    }
                }
                default: return body.optBoolean("device") ? device(body) : new FetchSource(Link.body("network", true), null);
            }
        } catch (FileNotFoundException | Resources.NotFoundException e) {
            return error(MISSING);
        } catch (IOException e) {
            Log.w(Factory.TAG, "nothing answered a page", e);
            return error("file".equals(scheme) ? MISSING : UNREACHED);
        } catch (SecurityException e) {
            return error(DENIED);
        }
    }

    private static FetchSource file(Page page, Uri address) throws IOException {
        String path = address.getPath();
        if (path == null) path = "";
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
            return error(DENIED);
        } else {
            stream = new FileInputStream(new File(path));
        }
        return head(200, mime(path), null, null, stream);
    }

    private static String mime(String path) {
        String end = path.substring(path.lastIndexOf('.') + 1).toLowerCase(Locale.ROOT);
        if (end.equals("js") || end.equals("mjs")) return "text/javascript";
        String known = MimeTypeMap.getSingleton().getMimeTypeFromExtension(end);
        return known == null ? "" : known;
    }

    /** What listens in 127.0.0.1 of the device: the app itself, as a rule. */
    private static FetchSource device(JSONObject body) throws IOException {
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
            try (java.io.OutputStream output = connection.getOutputStream()) {
                output.write(bytes);
            }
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
        return head(status, kind, null, headers, stream);
    }
}
