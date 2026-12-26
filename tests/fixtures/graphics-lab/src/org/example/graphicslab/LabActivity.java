package org.example.graphicslab;

import android.app.Activity;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Rect;
import android.graphics.SurfaceTexture;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.view.Choreographer;
import android.view.FrameMetrics;
import android.view.Gravity;
import android.view.PixelCopy;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.TextureView;
import android.view.View;
import android.view.Window;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Runs graphics cases in one process. A case is BACKEND.SCENE.LOAD, with
 * :FRAMES after it if not 60. They come in the extra "cases" of an intent, in
 * the file request.txt of the app's folder, or from the buttons.
 */
public final class LabActivity extends Activity {
    static final String TAG = "GraphicsLab";
    static final int VERSION = 1;
    /** A slow case draws fewer frames than asked, and says so with "cut". */
    static final long LONGEST_NS = 20_000_000_000L;
    static final List<String> BACKENDS = Arrays.asList("canvas", "gles", "glesbatch", "glesunder", "texture", "vulkan");
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ArrayDeque<String> waiting = new ArrayDeque<>();
    private FrameLayout root;
    private Gles gles;
    private String session = "manual";
    private boolean running, cold;
    private int passed, failed, unverified, unsupported;

    static String differs(Scene.Point p, int found) {
        for (int shift = 0; shift < 24; shift += 8)
            if (Math.abs((found >> shift & 255) - (p.color >> shift & 255)) > p.tolerance)
                return String.format("%d,%d expected %06x found %06x", p.x, p.y, p.color & 0xffffff, found & 0xffffff);
        return null;
    }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        root = new FrameLayout(this);
        setContentView(root);
        if (!take(getIntent())) menu();
    }
    @Override protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        take(intent);
    }
    @Override protected void onDestroy() {
        if (gles != null) gles.close();
        super.onDestroy();
    }

    private File folder() {
        File outside = getExternalFilesDir(null);
        return outside != null ? outside : getFilesDir();
    }
    private boolean take(Intent intent) {
        String cases = intent == null ? null : intent.getStringExtra("cases"), name = intent == null ? null : intent.getStringExtra("session");
        cold = intent != null && intent.getBooleanExtra("cold", false);
        File request = new File(folder(), "request.txt");
        if (cases == null && request.isFile()) {
            try {
                String[] lines = new String(Files.readAllBytes(request.toPath()), StandardCharsets.UTF_8).trim().split("\n");
                name = lines[0].trim();
                cases = lines.length > 1 ? lines[1].trim() : null;
            } catch (IOException e) { Log.e(TAG, "request", e); }
            if (!request.delete()) Log.e(TAG, "the request stays");
        }
        if (cases == null) return false;
        if (name == null || !name.matches("[A-Za-z0-9_-]{1,64}") || cases.length() > 100_000) {
            Log.e(TAG, "refused: session or cases");
            return false;
        }
        start(name, Arrays.asList(cases.split(",")));
        return true;
    }
    private void start(String name, List<String> cases) {
        if (running) { Log.e(TAG, "refused: busy with " + session); return; }
        session = name;
        waiting.addAll(cases);
        passed = failed = unverified = unsupported = 0;
        running = true;
        main.post(this::next);
    }

    private void menu() {
        LinearLayout list = new LinearLayout(this);
        list.setOrientation(LinearLayout.VERTICAL);
        list.setPadding(48, 160, 48, 160);
        TextView title = new TextView(this);
        title.setText(session.equals("manual") && passed + failed + unverified + unsupported == 0 ? "Graphics Lab"
            : passed + " passed, " + failed + " failed, " + unverified + " unverified, " + unsupported + " unsupported");
        list.addView(title);
        button(list, "Everything", all(null));
        for (String backend : BACKENDS) button(list, backend, all(backend));
        for (String scene : Scene.ALL.keySet()) {
            if (scene.startsWith("bad")) continue;
            List<String> growing = new ArrayList<>();
            for (int load : new int[] {1, 10, 100, 1000}) growing.add("canvas." + scene + "." + load);
            button(list, scene, growing);
        }
        ScrollView scroll = new ScrollView(this);
        scroll.addView(list);
        root.removeAllViews();
        root.addView(scroll);
    }
    private void button(LinearLayout list, String label, List<String> cases) {
        Button button = new Button(this);
        button.setText(label);
        button.setOnClickListener(v -> start("manual", cases));
        list.addView(button);
    }
    private static List<String> all(String only) {
        List<String> cases = new ArrayList<>();
        for (String backend : BACKENDS)
            if (only == null || only.equals(backend))
                for (String scene : Scene.ALL.keySet()) if (!scene.startsWith("bad")) cases.add(backend + "." + scene + ".10");
        return cases;
    }

    /** One case under way. */
    private final class Run {
        final String id, backend, name;
        final Scene scene;
        final int load, frames;
        final Samples draw = new Samples(), swap = new Samples(), interval = new Samples();
        final Samples[] stages = new Samples[STAGES.length];
        final long began = System.nanoTime();
        int step, calls, idleDraws = -1, width, height;
        String failure;

        Run(String text) {
            String[] whole = text.trim().split(":"), parts = whole[0].split("\\.");
            if (parts.length != 3 || whole.length > 2) throw new IllegalArgumentException("not a case");
            id = whole[0];
            backend = parts[0];
            name = parts[1];
            scene = Scene.ALL.get(name);
            load = Integer.parseInt(parts[2]);
            frames = whole.length > 1 ? Integer.parseInt(whole[1]) : 60;
            if (!BACKENDS.contains(backend) || scene == null || load < 1 || load > 100_000 || frames < 1 || frames > 100_000)
                throw new IllegalArgumentException("out of range");
            for (int i = 0; i < stages.length; ++i) stages[i] = new Samples();
        }
    }

    private void next() {
        String text = waiting.poll();
        if (text == null) { finishAll(); return; }
        Run run;
        try { run = new Run(text); }
        catch (IllegalArgumentException e) { ++failed; line("{\"id\":" + JSONObject.quote(text) + ",\"status\":\"fail\",\"failure\":\"bad case\"}"); main.post(this::next); return; }
        if (run.backend.equals("vulkan") || run.scene.needsCanvas() && !run.backend.equals("canvas")) { report(run, "unsupported"); return; }
        if (cold && gles != null) { gles.close(); gles = null; }
        root.removeAllViews();
        switch (run.backend) {
            case "canvas": canvas(run); break;
            case "texture": texture(run); break;
            default: surface(run);
        }
    }

    // Canvas, through the views and HWUI.
    private static final int[] METRICS = {FrameMetrics.LAYOUT_MEASURE_DURATION, FrameMetrics.DRAW_DURATION, FrameMetrics.SYNC_DURATION,
        FrameMetrics.COMMAND_ISSUE_DURATION, FrameMetrics.SWAP_BUFFERS_DURATION, FrameMetrics.TOTAL_DURATION, 12 /* GPU_DURATION, API 31 */};
    private static final String[] STAGES = {"layout", "record", "sync", "issue", "swap", "total", "gpu"};
    private final class SceneView extends View {
        private final Run run;
        private final CanvasSink sink = new CanvasSink();
        int draws;
        SceneView(Run run) { super(LabActivity.this); this.run = run; }
        @Override protected void onDraw(Canvas canvas) {
            long start = System.nanoTime();
            sink.canvas = canvas;
            run.width = getWidth();
            run.height = getHeight();
            run.scene.draw(sink, run.load, run.step, run.width, run.height);
            run.scene.canvasOnly(canvas, run.load, run.step, run.width, run.height);
            run.draw.add(System.nanoTime() - start);
            ++draws;
        }
    }
    private void canvas(Run run) {
        SceneView view = new SceneView(run);
        root.addView(view);
        Window.OnFrameMetricsAvailableListener listener = (window, metrics, dropped) -> {
            for (int i = 0; i < METRICS.length; ++i) {
                if (METRICS[i] == 12 && Build.VERSION.SDK_INT < 31) continue;
                long value = metrics.getMetric(METRICS[i]);
                if (value >= 0) run.stages[i].add(value);
            }
        };
        getWindow().addOnFrameMetricsAvailableListener(listener, main);
        Runnable end = () -> capture(run, view, () -> getWindow().removeOnFrameMetricsAvailableListener(listener));
        if (run.scene.still()) { still(run, () -> view.draws, end); return; }
        Choreographer.getInstance().postFrameCallback(new Choreographer.FrameCallback() {
            long before;
            @Override public void doFrame(long now) {
                if (before != 0) run.interval.add(now - before);
                before = now;
                if (view.draws > 0 && (run.step == run.frames - 1 || System.nanoTime() - run.began > LONGEST_NS)) { main.postDelayed(end, 100); return; }
                if (view.draws > 0) ++run.step;
                view.invalidate();
                Choreographer.getInstance().postFrameCallback(this);
            }
        });
    }
    private interface Counter { int count(); }
    /** Lets the window settle and then expects not a single new frame. */
    private void still(Run run, Counter draws, Runnable end) {
        main.postDelayed(() -> {
            int before = draws.count();
            main.postDelayed(() -> {
                run.idleDraws = draws.count() - before;
                if (before == 0) run.failure = "never drawn";
                else if (run.idleDraws > 0) run.failure = run.idleDraws + " frames that nobody asked for";
                end.run();
            }, 1500);
        }, 700);
    }

    // OpenGL ES, in a layer of its own or inside the window.
    private void draw(Run run, Object window, View view) {
        if (gles == null) gles = new Gles();
        gles.run(window, run.scene, run.load, run.frames, run.backend.equals("glesbatch"), run.draw, run.swap, run.interval,
            (failure, step, calls) -> main.postDelayed(() -> {
                run.failure = failure;
                run.step = step;
                run.calls = calls;
                capture(run, view, () -> gles.release());
            }, 150));
    }
    private void surface(Run run) {
        SurfaceView view = new SurfaceView(this);
        view.getHolder().addCallback(new SurfaceHolder.Callback() {
            private boolean started;
            @Override public void surfaceCreated(SurfaceHolder holder) { }
            @Override public void surfaceDestroyed(SurfaceHolder holder) { }
            @Override public void surfaceChanged(SurfaceHolder holder, int format, int w, int h) {
                if (started) return;
                started = true;
                run.width = w;
                run.height = h;
                if (run.backend.equals("glesunder")) {
                    // Half clear, like a dialog, so the system has to mix the
                    // two layers. The capture reads the layer alone: the mix
                    // is checked on the screen.
                    View panel = new View(LabActivity.this);
                    panel.setBackgroundColor(0x80ff0000);
                    root.addView(panel, new FrameLayout.LayoutParams(w / 2, h / 2, Gravity.CENTER));
                }
                draw(run, holder, view);
            }
        });
        root.addView(view);
    }
    private void texture(Run run) {
        TextureView view = new TextureView(this);
        view.setSurfaceTextureListener(new TextureView.SurfaceTextureListener() {
            @Override public void onSurfaceTextureAvailable(SurfaceTexture texture, int w, int h) {
                run.width = w;
                run.height = h;
                draw(run, texture, view);
            }
            @Override public void onSurfaceTextureSizeChanged(SurfaceTexture texture, int w, int h) { }
            @Override public boolean onSurfaceTextureDestroyed(SurfaceTexture texture) { return true; }
            @Override public void onSurfaceTextureUpdated(SurfaceTexture texture) { }
        });
        root.addView(view);
    }

    /** Compares what the system holds with what the scene must look like. */
    private void capture(Run run, View view, Runnable clean) {
        if (run.width == 0) { run.failure = "no size"; clean.run(); report(run, "fail"); return; }
        Bitmap picture = Bitmap.createBitmap(run.width, run.height, Bitmap.Config.ARGB_8888);
        PixelCopy.OnPixelCopyFinishedListener judge = result -> {
            clean.run();
            if (run.failure != null) { report(run, "fail"); return; }
            if (result != PixelCopy.SUCCESS) { run.failure = "no capture: " + result; report(run, "unverified"); return; }
            for (Scene.Point p : run.scene.expect(run.load, run.step, run.width, run.height)) {
                String wrong = differs(p, picture.getPixel(p.x, p.y));
                if (wrong != null) { run.failure = "system " + wrong; break; }
            }
            report(run, run.failure == null ? "pass" : "fail");
        };
        try {
            if (view instanceof SurfaceView) PixelCopy.request((SurfaceView) view, picture, judge, main);
            else {
                int[] at = new int[2];
                view.getLocationInWindow(at);
                PixelCopy.request(getWindow(), new Rect(at[0], at[1], at[0] + run.width, at[1] + run.height), picture, judge, main);
            }
        } catch (IllegalArgumentException e) { judge.onPixelCopyFinished(PixelCopy.ERROR_SOURCE_NO_DATA); }
    }

    private void report(Run run, String status) {
        switch (status) {
            case "pass": ++passed; break;
            case "fail": ++failed; break;
            case "unverified": ++unverified; break;
            default: ++unsupported;
        }
        try {
            JSONObject o = new JSONObject().put("lab", VERSION).put("session", session).put("id", run.id).put("status", status)
                .put("failure", run.failure).put("backend", run.backend).put("scene", run.name).put("load", run.load).put("cold", cold);
            if (!status.equals("unsupported")) {
                o.put("size", new JSONArray(new int[] {run.width, run.height})).put("frames", run.draw.count()).put("cut", !run.scene.still() && run.draw.count() < run.frames)
                    .put("began_ns", run.began).put("ended_ns", System.nanoTime()).put("app_ms", run.draw.summary()).put("interval_ms", run.interval.summary());
                if (run.swap.count() > 0) o.put("swap_ms", run.swap.summary()).put("draw_calls", run.calls);
                if (run.idleDraws >= 0) o.put("idle_draws", run.idleDraws);
                JSONObject stages = new JSONObject();
                for (int i = 0; i < STAGES.length; ++i) if (run.stages[i].count() > 0) stages.put(STAGES[i], run.stages[i].summary());
                if (stages.length() > 0) o.put("hwui_ms", stages).put("hwui_frames", run.stages[5].count());
            }
            line(o.toString());
        } catch (JSONException e) { throw new IllegalStateException(e); }
        main.post(this::next);
    }
    private void line(String text) {
        Log.i(TAG, text);
        File out = new File(folder(), session + ".jsonl");
        try (FileOutputStream file = new FileOutputStream(out, true)) { file.write((text + "\n").getBytes(StandardCharsets.UTF_8)); }
        catch (IOException e) { Log.e(TAG, "result not kept", e); }
    }
    private void finishAll() {
        running = false;
        line("{\"session\":\"" + session + "\",\"done\":true,\"device\":" + JSONObject.quote(Build.MODEL) + ",\"sdk\":" + Build.VERSION.SDK_INT
            + ",\"refresh_hz\":" + getDisplay(this) + ",\"pass\":" + passed + ",\"fail\":" + failed + ",\"unverified\":" + unverified + ",\"unsupported\":" + unsupported + "}");
        menu();
    }
    private static float getDisplay(Activity a) { return a.getWindowManager().getDefaultDisplay().getRefreshRate(); }
}
