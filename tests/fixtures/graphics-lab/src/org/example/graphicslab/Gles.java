package org.example.graphicslab;

import static android.opengl.EGL14.*;

import android.opengl.EGLConfig;
import android.opengl.EGLContext;
import android.opengl.EGLDisplay;
import android.opengl.EGLSurface;
import android.opengl.GLES20;
import android.os.Handler;
import android.os.HandlerThread;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;

/** One thread and one context for all cases, unless a cold start is asked for. */
final class Gles {
    /** What the app itself drew, before the system had any part in it. */
    interface Done { void done(String failure, int step, int calls); }

    private final HandlerThread thread = new HandlerThread("lab-gles");
    private final Handler handler;
    private EGLDisplay display;
    private EGLContext context;
    private EGLConfig config;
    private GlesSink single, batched;
    private EGLSurface surface = EGL_NO_SURFACE;

    Gles() { thread.start(); handler = new Handler(thread.getLooper()); }

    void run(Object window, Scene scene, int load, int frames, boolean batch, Samples draw, Samples swap, Samples interval, Done done) {
        handler.post(() -> {
            String failure;
            int[] last = {0, 0};
            try { failure = frames(window, scene, load, frames, batch, draw, swap, interval, last); }
            catch (RuntimeException e) { failure = e.toString(); }
            done.done(failure, last[0], last[1]);
        });
    }
    private static void check(boolean ok, String what) {
        if (!ok) throw new IllegalStateException(what + " egl=0x" + Integer.toHexString(eglGetError()));
    }
    private void open() {
        if (context != null) return;
        display = eglGetDisplay(EGL_DEFAULT_DISPLAY);
        check(eglInitialize(display, new int[1], 0, new int[1], 0), "initialize");
        int[] wanted = {EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT, EGL_SURFACE_TYPE, EGL_WINDOW_BIT,
            EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8, EGL_ALPHA_SIZE, 8, EGL_NONE};
        EGLConfig[] found = new EGLConfig[1];
        int[] count = new int[1];
        check(eglChooseConfig(display, wanted, 0, found, 0, 1, count, 0) && count[0] == 1, "config");
        config = found[0];
        context = eglCreateContext(display, config, EGL_NO_CONTEXT, new int[] {EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE}, 0);
        check(context != EGL_NO_CONTEXT, "context");
    }
    private String frames(Object window, Scene scene, int load, int frames, boolean batch, Samples draw, Samples swap, Samples interval, int[] last) {
        open();
        surface = eglCreateWindowSurface(display, config, window, new int[] {EGL_NONE}, 0);
        check(surface != EGL_NO_SURFACE, "surface");
        check(eglMakeCurrent(display, surface, surface, context), "current");
        int[] size = new int[2];
        eglQuerySurface(display, surface, EGL_WIDTH, size, 0);
        eglQuerySurface(display, surface, EGL_HEIGHT, size, 1);
        if (single == null) { single = new GlesSink(false); batched = new GlesSink(true); }
        GlesSink sink = batch ? batched : single;
        String failure = null;
        int total = scene.still() ? 1 : frames;
        long before = 0;
        long began = System.nanoTime();
        for (int step = 0; step < total; ++step) {
            long start = System.nanoTime();
            sink.begin(size[0], size[1]);
            scene.draw(sink, load, step, size[0], size[1]);
            sink.end();
            long drawn = System.nanoTime();
            if (step < total - 1 && drawn - began > LabActivity.LONGEST_NS) total = step + 1;
            if (step == total - 1) failure = own(scene.expect(load, step, size[0], size[1]), size[1]);
            long swapping = System.nanoTime();
            check(eglSwapBuffers(display, surface), "swap");
            long end = System.nanoTime();
            draw.add(drawn - start);
            swap.add(end - swapping);
            if (before != 0) interval.add(end - before);
            before = end;
            last[0] = step;
            last[1] = sink.calls;
        }
        int error = GLES20.glGetError();
        return failure == null && error != 0 ? "gl error 0x" + Integer.toHexString(error) : failure;
    }
    /** The system can copy the last frame only while its producer is there. */
    void release() {
        handler.post(() -> {
            if (surface == EGL_NO_SURFACE) return;
            eglMakeCurrent(display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
            eglDestroySurface(display, surface);
            surface = EGL_NO_SURFACE;
        });
    }
    private static String own(Scene.Point[] points, int height) {
        ByteBuffer pixel = ByteBuffer.allocateDirect(4).order(ByteOrder.nativeOrder());
        for (Scene.Point p : points) {
            GLES20.glReadPixels(p.x, height - 1 - p.y, 1, 1, GLES20.GL_RGBA, GLES20.GL_UNSIGNED_BYTE, pixel);
            int found = 0xff000000 | (pixel.get(0) & 255) << 16 | (pixel.get(1) & 255) << 8 | pixel.get(2) & 255;
            String wrong = LabActivity.differs(p, found);
            if (wrong != null) return "app " + wrong;
        }
        return null;
    }
    void close() {
        release();
        handler.post(() -> {
            if (context != null) { eglDestroyContext(display, context); eglTerminate(display); }
            context = null;
            thread.quit();
        });
    }
}
