package org.example.task;

import android.app.Activity;
import android.app.PendingIntent;
import android.content.Intent;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;
import java.util.TreeSet;

/**
 * Opens its own Activities in every way that can reuse one of the task,
 * and logs what each of them is told. Nothing has to be touched.
 */
public class Steps {
    private static final String TAG = "TaskProbe";
    private static final long PAUSE_MS = 1500;
    private static final int NEW_TASK = Intent.FLAG_ACTIVITY_NEW_TASK;
    private static final int CLEAR_TOP = Intent.FLAG_ACTIVITY_CLEAR_TOP;
    private static final int SINGLE_TOP = Intent.FLAG_ACTIVITY_SINGLE_TOP;

    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    private static final List<String> SEEN = new ArrayList<>();
    /** Android does not order these among themselves. */
    private static final TreeSet<String> GONE = new TreeSet<>();
    private static Step top;
    private static int step;

    /** One that names itself, the instance and the Intent in every line. */
    public abstract static class Step extends Activity {
        private static int instances;
        private final String name = getClass().getSimpleName() + instances++;

        @Override
        protected void onCreate(Bundle state) {
            super.onCreate(state);
            TextView text = new TextView(this);
            text.setText(name);
            setContentView(text);
            SEEN.add(name + ".create(" + action(getIntent()) + ")");
            if (instances == 1) {
                MAIN.postDelayed(Steps::next, PAUSE_MS);
            }
        }

        @Override
        protected void onNewIntent(Intent intent) {
            super.onNewIntent(intent);
            SEEN.add(name + ".new(" + action(intent) + " was " + action(getIntent()) + ")");
        }

        @Override
        protected void onActivityResult(int request, int code, Intent data) {
            SEEN.add(name + ".result(" + request + " " + code + ")");
        }

        @Override
        protected void onResume() {
            super.onResume();
            top = this;
            SEEN.add(name + ".resume");
        }

        @Override
        protected void onDestroy() {
            super.onDestroy();
            GONE.add(name);
        }
    }

    public static class A extends Step { }

    public static class B extends Step { }

    public static class C extends Step { }

    public static class D extends Step { }

    /** Opens the next one and finishes in onCreate, so it never draws. */
    public static class E extends Activity {
        @Override
        protected void onCreate(Bundle state) {
            super.onCreate(state);
            SEEN.add("E.create(" + action(getIntent()) + ")");
            Class<?> next = step == 21 ? B.class : D.class;
            if (step >= 20) {
                finish();
            }
            if (step != 22) {
                startActivity(new Intent("from" + step, null, this, next));
            }
            finish();
        }
    }

    private static String action(Intent intent) {
        String action = intent.getAction();
        return action == null ? "-" : action.substring(action.lastIndexOf('.') + 1);
    }

    private static Intent to(Class<?> target, int flags) {
        return new Intent("step" + step, null, top, target).addFlags(flags);
    }

    private static void next() {
        Log.i(TAG, step + " " + SEEN + (GONE.isEmpty() ? "" : " gone " + GONE));
        SEEN.clear();
        GONE.clear();
        step++;
        try {
            if (!run()) {
                Log.i(TAG, "end");
                return;
            }
        } catch (RuntimeException | PendingIntent.CanceledException error) {
            SEEN.add("threw " + error.getClass().getSimpleName());
        }
        MAIN.postDelayed(Steps::next, PAUSE_MS);
    }

    private static boolean run() throws PendingIntent.CanceledException {
        switch (step) {
            case 1: top.startActivity(to(B.class, 0)); break;
            case 2: top.startActivity(to(C.class, 0)); break;
            case 3: top.startActivity(to(C.class, 0)); break;
            case 4: top.startActivity(to(B.class, SINGLE_TOP)); break;
            case 5: top.startActivity(to(C.class, CLEAR_TOP)); break;
            case 6: top.startActivity(to(B.class, CLEAR_TOP)); break;
            case 7: top.startActivity(to(D.class, 0)); break;
            case 8: top.startActivity(to(A.class, CLEAR_TOP | SINGLE_TOP)); break;
            case 9: top.startActivityForResult(to(C.class, 0), 9); break;
            case 10: top.startActivityForResult(to(C.class, 0), 10); break;
            case 11: top.startActivity(to(A.class, CLEAR_TOP | SINGLE_TOP)); break;
            case 12:
                // The Intent of the launcher only brings the task to the front.
                top.startActivity(top.getPackageManager()
                        .getLaunchIntentForPackage(top.getPackageName()));
                break;
            case 13: top.startActivity(to(B.class, 0)); break;
            case 14:
                top.startActivity(to(D.class, NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK));
                break;
            case 15:
                PendingIntent.getActivity(top, 1, to(C.class, 0), PendingIntent.FLAG_IMMUTABLE)
                        .send();
                break;
            case 16:
                PendingIntent.getActivity(top, 2, to(C.class, 0), PendingIntent.FLAG_IMMUTABLE)
                        .send();
                break;
            case 17:
                // Finishing first, then opening: the new one takes its place.
                Step old = top;
                old.finish();
                old.startActivity(to(B.class, 0));
                break;
            // Through one that never draws: to a covered one, twice to the one
            // right below, to a new one, and to nothing.
            case 18: top.startActivity(to(E.class, 0)); break;
            case 19:
                PendingIntent.getActivity(top, 3, to(E.class, 0), PendingIntent.FLAG_IMMUTABLE)
                        .send();
                break;
            case 20: top.startActivity(to(E.class, 0)); break;
            case 21: top.startActivity(to(E.class, 0)); break;
            case 22: top.startActivity(to(E.class, 0)); break;
            case 23: top.startActivity(to(C.class, 0)); break;
            default: return false;
        }
        return true;
    }
}
