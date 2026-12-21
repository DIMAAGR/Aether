package dev.aether.probes.lifecycle;

import android.app.Activity;
import android.app.Instrumentation;
import android.content.Intent;
import android.os.Bundle;
import android.os.Process;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

// One process per fixture. Only the application main thread writes this log.
public final class LifecycleProbe extends Instrumentation {
    private static final ArrayList<String> events = new ArrayList<>();
    private static final CountDownLatch completed = new CountDownLatch(1);
    private static Caller caller;
    private static Child child;

    public abstract static class Screen extends Activity {
        void mark(String event) {
            events.add((this == caller ? "a" : this == child ? "b" : "unknown")
                    + "." + event + "," + Process.myPid() + "," + Process.myTid()
                    + "," + getTaskId() + "," + isFinishing());
        }

        @Override protected void onCreate(Bundle saved) {
            super.onCreate(saved);
            if (this instanceof Caller && caller == null) caller = (Caller)this;
            if (this instanceof Child && child == null) child = (Child)this;
            mark(saved == null ? "create" : "recreate");
            TextView view = new TextView(this);
            view.setText(this == caller ? "7+8" : "Second page");
            setContentView(view);
            getWindow().getDecorView().getViewTreeObserver().registerFrameCommitCallback(() -> {
                mark("frame");
                if (this == caller) startActivity(new Intent(this, Child.class));
            });
        }

        @Override protected void onStart() { super.onStart(); mark("start"); }
        @Override protected void onResume() { super.onResume(); mark("resume"); }
        @Override protected void onPause() { super.onPause(); mark("pause"); }
        @Override protected void onStop() {
            super.onStop();
            mark("stop");
            if (this == caller && !isFinishing()) {
                getMainExecutor().execute(() -> child.finish());
            }
        }
        @Override protected void onSaveInstanceState(Bundle out) {
            super.onSaveInstanceState(out);
            mark("save");
        }
        @Override protected void onRestart() { super.onRestart(); mark("restart"); }
        @Override protected void onDestroy() {
            super.onDestroy();
            mark("destroy");
            if (this == child) caller.finish();
            if (this == caller) completed.countDown();
        }
    }

    public static final class Caller extends Screen {}
    public static final class Child extends Screen {}

    @Override public void onCreate(Bundle args) { start(); }
    @Override public void onStart() {
        startActivitySync(new Intent(getTargetContext(), Caller.class)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        boolean done;
        try {
            done = completed.await(20, TimeUnit.SECONDS);
        } catch (InterruptedException e) {
            throw new AssertionError(e);
        }
        Bundle result = new Bundle();
        runOnMainSync(() -> result.putString("events", String.join("|", events)));
        finish(done ? Activity.RESULT_OK : Activity.RESULT_CANCELED, result);
    }
}
