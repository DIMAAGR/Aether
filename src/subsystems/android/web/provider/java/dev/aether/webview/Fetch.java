package dev.aether.webview;

import android.util.Base64;
import android.util.Log;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.io.IOException;
import java.io.InputStream;
import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.json.JSONObject;

/**
 * What a page asks for. The app answers first, as `shouldInterceptRequest`,
 * then its files and what listens in the device. The rest is of the network.
 */
final class Fetch {
    private static final int PIECE = 180_000;
    /** One question at a time and never in the main thread, as Chromium does. */
    private static final ExecutorService QUESTIONS = Executors.newSingleThreadExecutor(task -> thread(task, "WebViewIntercept"));
    private static final ExecutorService READERS = Executors.newCachedThreadPool(task -> thread(task, "WebViewReader"));

    private final Page page;
    // The number belongs to Courier. A Job identifies one lifetime of that
    // number, including the interval before the client supplies a stream.
    // The map monitor protects publication, replacement and revocation. Never
    // hold it across app callbacks, Binder, blocking reads or stream.close().
    private static final class Job {
        InputStream stream;
    }
    private final Map<Integer, Job> open = new HashMap<>();
    private boolean ended;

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
            Job revoked;
            synchronized (open) {
                revoked = open.remove(id);
            }
            if (revoked != null) close(revoked.stream);
            // New couriers drop the pending callback and cancel one-way.
            if (request != 0) page.answer(request, Link.body());
            return;
        }
        if (body.optBoolean("next")) {
            Job job;
            synchronized (open) {
                if (ended) return;
                Job candidate = open.get(id);
                job = candidate != null && candidate.stream != null ? candidate : null;
            }
            // Capture before queuing. Looking up by number in the worker
            // could consume a piece of a subsequent transfer.
            if (job == null) page.answer(request, Link.body("end", true));
            else READERS.execute(() -> next(request, id, job));
            return;
        }
        Job job = new Job();
        Job previous;
        synchronized (open) {
            if (ended) return;
            previous = open.put(id, job);
        }
        if (previous != null) close(previous.stream);
        QUESTIONS.execute(() -> {
            if (!current(id, job)) return;
            WebResourceResponse given =
                    page.getWebViewClient().shouldInterceptRequest(page.view, new Page.Request(body));
            if (given != null) {
                int status = given.getStatusCode();
                publish(request, id, job, FetchSource.head(status == 0 ? 200 : status, given.getMimeType(),
                        given.getEncoding(), given.getResponseHeaders(), given.getData()));
            } else if (current(id, job)) {
                READERS.execute(() -> {
                    if (current(id, job)) publish(request, id, job, FetchSource.own(page, body));
                });
            }
        });
    }

    private boolean current(int id, Job job) {
        synchronized (open) {
            return open.get(id) == job;
        }
    }

    /** Only a successful header transfers responsibility for a stream.
     * A result that lost the race to cancellation still owns its stream. */
    private void publish(int request, int id, Job job, FetchSource result) {
        boolean deliver;
        synchronized (open) {
            deliver = open.get(id) == job;
            if (deliver) {
                if (result.stream == null) open.remove(id);
                else job.stream = result.stream;
            }
        }
        if (deliver) page.answer(request, result.header);
        else close(result.stream);
    }

    void end() {
        Job[] revoked;
        synchronized (open) {
            if (ended) return;
            ended = true;
            revoked = open.values().toArray(new Job[0]);
            open.clear();
        }
        for (Job job : revoked) close(job.stream);
    }

    static void close(InputStream stream) {
        if (stream == null) return;
        try {
            stream.close();
        } catch (IOException e) {
            Log.w(Factory.TAG, "a stream of the app did not close", e);
        }
    }

    private void next(int request, int id, Job job) {
        if (!current(id, job)) return;
        byte[] bytes = new byte[PIECE];
        int size;
        try {
            size = job.stream.read(bytes);
        } catch (IOException e) {
            // Closing an in-flight stream can interrupt a blocked read.
            if (!current(id, job)) return;
            Log.w(Factory.TAG, "a stream of the app ended early", e);
            size = -1;
        }
        synchronized (open) {
            if (open.get(id) != job) return;
            if (size < 0) open.remove(id);
        }
        if (size < 0) close(job.stream);
        page.answer(request, Link.body("data", size <= 0 ? "" : Base64.encodeToString(bytes, 0, size, Base64.NO_WRAP),
                "end", size < 0));
    }
}
