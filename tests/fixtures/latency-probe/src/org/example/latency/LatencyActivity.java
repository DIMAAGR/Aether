package org.example.latency;

import android.app.Activity;
import android.app.ActivityManager;
import android.app.AlarmManager;
import android.app.KeyguardManager;
import android.content.ClipboardManager;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.os.Bundle;
import android.os.SystemClock;
import android.util.Log;
import android.view.Choreographer;
import android.view.MotionEvent;
import android.view.View;

import java.util.Arrays;

/**
 * Times what an app can see of the system, with the same APK on Android and
 * on Aether: calls that no client cache answers, the pace of an animation, and
 * the steps of a touch. One line per measurement, in microseconds.
 */
public final class LatencyActivity extends Activity {
    private static final int CALLS = 1000, FRAMES = 300;

    private interface Call {
        Object run();
    }

    private Page page;

    @Override
    public void onCreate(Bundle state) {
        super.onCreate(state);
        setContentView(page = new Page());
        // After the first frames, so that the opening is not measured here.
        page.postDelayed(this::calls, 1500);
    }

    private void calls() {
        ActivityManager activities = getSystemService(ActivityManager.class);
        ActivityManager.MemoryInfo memory = new ActivityManager.MemoryInfo();
        time("ipc getMemoryInfo", () -> {
            activities.getMemoryInfo(memory);
            return null;
        });
        AlarmManager alarms = getSystemService(AlarmManager.class);
        time("ipc canScheduleExactAlarms", alarms::canScheduleExactAlarms);
        KeyguardManager keyguard = getSystemService(KeyguardManager.class);
        time("ipc isKeyguardLocked", keyguard::isKeyguardLocked);
        ClipboardManager clipboard = getSystemService(ClipboardManager.class);
        time("ipc hasPrimaryClip", clipboard::hasPrimaryClip);
        time("local uptimeMillis", SystemClock::uptimeMillis);
        page.animateFrames();
    }

    private static void time(String name, Call call) {
        long[] spent = new long[CALLS];
        try {
            for (int i = 0; i < 100; i++) call.run();
            for (int i = 0; i < CALLS; i++) {
                long start = System.nanoTime();
                call.run();
                spent[i] = System.nanoTime() - start;
            }
        } catch (RuntimeException error) {
            Log.i("Latency", name + " " + error);
            return;
        }
        report(name, spent);
    }

    private static void report(String name, long[] nanos) {
        Arrays.sort(nanos);
        int n = nanos.length;
        Log.i("Latency", String.format(java.util.Locale.ROOT, "%s n=%d p50=%.1f p95=%.1f p99=%.1f max=%.1f", name, n,
                nanos[n / 2] / 1e3, nanos[n * 95 / 100] / 1e3, nanos[n * 99 / 100] / 1e3, nanos[n - 1] / 1e3));
    }

    /** Full-width text that moves each frame, then a counter of touches. */
    private final class Page extends View implements Choreographer.FrameCallback {
        private final Paint text = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final long[] period = new long[FRAMES], drawing = new long[FRAMES];
        private int frame = -1, taps;
        private long last, called;
        private long[] tap;

        Page() {
            super(LatencyActivity.this);
            text.setTextSize(48);
            setOnClickListener(v -> {
                called = System.nanoTime();
                taps++;
                tap[2] = called;
                invalidate();
            });
        }

        void animateFrames() {
            frame = 0;
            last = 0;
            Choreographer.getInstance().postFrameCallback(this);
        }

        @Override
        public void doFrame(long time) {
            if (last != 0) period[frame++] = time - last;
            last = time;
            if (frame == FRAMES) {
                report("frame period", period);
                report("frame drawing", drawing);
                Log.i("Latency", "ready");
                return;
            }
            invalidate();
            Choreographer.getInstance().postFrameCallback(this);
        }

        @Override
        public boolean dispatchTouchEvent(MotionEvent event) {
            long now = System.nanoTime();
            if (event.getActionMasked() == MotionEvent.ACTION_UP) tap = new long[] {event.getEventTimeNanos(), now, 0, 0};
            return super.dispatchTouchEvent(event);
        }

        @Override
        protected void onDraw(Canvas canvas) {
            long start = System.nanoTime();
            canvas.drawColor(Color.WHITE);
            int shift = Math.max(frame, 0) * 7 % 100;
            for (int row = 0; row < 24; row++) {
                canvas.drawText("Aether latency " + row + " · " + taps, 40, 100 + row * 100 - shift, text);
            }
            long end = System.nanoTime();
            if (frame >= 0 && frame < FRAMES) drawing[frame] = end - start;
            if (tap != null && tap[2] != 0) {
                Log.i("Latency", String.format(java.util.Locale.ROOT,
                        "tap %d event-dispatch=%.1f dispatch-callback=%.1f callback-draw=%.1f draw=%.1f", taps,
                        (tap[1] - tap[0]) / 1e3, (tap[2] - tap[1]) / 1e3, (start - tap[2]) / 1e3, (end - start) / 1e3));
                tap = null;
            }
        }
    }
}
