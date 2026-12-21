package dev.aether.probes.priority;

import android.app.Activity;
import android.app.Instrumentation;
import android.os.Bundle;
import android.os.HandlerThread;
import android.os.Process;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Paths;

// Public SDK and NDK calls only. The request is made by HandlerThread itself,
// just as it is in QueuedWork.getHandler on Android 15.
public final class PriorityProbe extends Instrumentation {
    private static String sample() {
        int tid = Process.myTid();
        String groups;
        try {
            groups = String.join(";", Files.readAllLines(
                    Paths.get("/proc/self/task/" + tid + "/cgroup")));
        } catch (IOException e) {
            groups = "unavailable-" + e.getClass().getSimpleName();
        }
        return Process.myUid() + "," + tid + "," + Process.getThreadPriority(tid)
                + "," + Thread.currentThread().getPriority() + "," + groups;
    }

    static {
        System.loadLibrary("priority_child");
    }

    private static native String nativeChild();

    // AsyncTask asks for 10. The others bound the two host classes proposed for
    // 1 to 19 and cover the values of Java priorities 1 to 4.
    private static final int[] LOWERED = {1, 9, 10, 13, 16, 19};

    private static final class Worker extends HandlerThread {
        final Bundle states = new Bundle();
        int original;

        Worker() {
            super("priority-probe", Process.THREAD_PRIORITY_FOREGROUND);
        }

        @Override public void run() {
            original = Process.getThreadPriority(Process.myTid());
            states.putString("before", sample());
            super.run();
        }

        private void observeChild(String label) {
            Thread child = new Thread(() -> states.putString(label, sample()));
            child.start();
            try {
                child.join();
            } catch (InterruptedException e) {
                throw new AssertionError(e);
            }
        }

        @Override protected void onLooperPrepared() {
            states.putString("foreground", sample());
            states.putString("nativeForeground", nativeChild());
            observeChild("child");
            Process.setThreadPriority(original);
            states.putString("restored", sample());
            int initial = getPriority();
            try {
                setPriority(Thread.NORM_PRIORITY + 1);
                states.putString("managed", sample());
                states.putString("nativeManaged", nativeChild());
                observeChild("managedChild");
            } finally {
                setPriority(initial);
            }
            states.putString("managedRestored", sample());
            states.putString("nativeRestored", nativeChild());
            observeLowered();
            quit();
        }

        private void observeLowered() {
            for (int nice : LOWERED) {
                Process.setThreadPriority(nice);
                states.putString("lowered" + nice, sample());
                states.putString("nativeLowered" + nice, nativeChild());
                Process.setThreadPriority(original);
                states.putString("loweredRestored" + nice, sample());
            }
            Process.setThreadPriority(Process.THREAD_PRIORITY_BACKGROUND);
            Process.setThreadPriority(Process.THREAD_PRIORITY_FOREGROUND);
            states.putString("raised", sample());
            Process.setThreadPriority(original);
            states.putString("raisedRestored", sample());
            int initial = getPriority();
            for (int level = Thread.MIN_PRIORITY; level < Thread.NORM_PRIORITY; level++) {
                setPriority(level);
                states.putString("java" + level, sample());
            }
            setPriority(initial);
            states.putString("javaRestored", sample());
        }
    }

    @Override public void onCreate(Bundle arguments) {
        start();
    }

    @Override public void onStart() {
        String caller = sample();
        Worker worker = new Worker();
        worker.start();
        try {
            worker.join(5000);
        } catch (InterruptedException e) {
            throw new AssertionError(e);
        }
        if (worker.isAlive()) throw new AssertionError("worker timeout");
        worker.states.putString("creator", caller);
        worker.states.putString("after", sample());
        finish(Activity.RESULT_OK, worker.states);
    }
}
