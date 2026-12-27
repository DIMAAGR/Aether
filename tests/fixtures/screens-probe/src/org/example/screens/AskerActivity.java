package org.example.screens;

import android.accounts.AccountManager;
import android.accounts.AccountManagerFuture;
import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.ResultReceiver;
import android.util.Log;

import android.view.View;
import java.util.TreeSet;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;

/** Opens the screens of the owner, one after the other, and says what came back. */
public final class AskerActivity extends Activity {
    private static final String OWNER = "org.example.screens";
    private static boolean started;
    private final BlockingQueue<String> results = new LinkedBlockingQueue<>();
    private final BlockingQueue<String> screens = new LinkedBlockingQueue<>();
    /** Without onStop: a screen this short may leave before it. */
    private final StringBuffer life = new StringBuffer();

    private interface Question {
        Object ask() throws Exception;
    }

    private static void say(String name, Object answer) {
        Log.i("ScreensProbe", "ask." + name + "=" + answer);
    }

    private static void step(String name, Question question) {
        try {
            say(name, question.ask());
        } catch (Throwable failure) {
            say(name, failure.getClass().getName());
            Log.i("ScreensProbeDetail", name, failure);
        }
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        // A window without content may fail in its first drawing.
        setContentView(new View(this));
        if (started) return;
        started = true;
        new Thread(this::ask, "asker").start();
    }

    @Override
    protected void onResume() {
        super.onResume();
        life.append("resume ");
    }

    @Override
    protected void onPause() {
        super.onPause();
        life.append("pause ");
    }

    @Override
    protected void onActivityResult(int request, int code, Intent data) {
        life.append("result ");
        results.add(request + ":" + code + ":" + (data == null ? "none" : data.getAction() + " " + data.getData()
                + " " + text(data.getExtras())));
    }

    private static String text(Bundle bundle) {
        if (bundle == null) return "none";
        StringBuilder line = new StringBuilder();
        for (String key : new TreeSet<>(bundle.keySet())) line.append(key).append('=').append(bundle.get(key)).append(' ');
        return line.toString().trim();
    }

    private static String next(BlockingQueue<String> queue, int seconds) throws InterruptedException {
        String next = queue.poll(seconds, TimeUnit.SECONDS);
        return next == null ? "nothing" : next;
    }

    private Intent screen(String name, String how) {
        return new Intent().setClassName(OWNER, OWNER + "." + name).putExtra("how", how).putExtra("text", "ação");
    }

    private Intent told(Intent intent) {
        // Of the class of the platform, so that the owner can read it.
        ResultReceiver plain = new ResultReceiver(new Handler(Looper.getMainLooper())) {
            @Override
            protected void onReceiveResult(int code, Bundle said) {
                screens.add(text(said));
            }
        };
        android.os.Parcel parcel = android.os.Parcel.obtain();
        plain.writeToParcel(parcel, 0);
        parcel.setDataPosition(0);
        ResultReceiver sent = ResultReceiver.CREATOR.createFromParcel(parcel);
        parcel.recycle();
        return intent.putExtra("receiver", sent);
    }

    /** The screen covers this Activity, which must be in front again. */
    private void settle() throws InterruptedException {
        for (int i = 0; i < 100 && !hasWindowFocus(); i++) Thread.sleep(100);
        Thread.sleep(500);
        results.clear();
        screens.clear();
        life.setLength(0);
    }

    private void start(String name, Intent intent) throws InterruptedException {
        settle();
        step(name, () -> {
            startActivity(intent);
            return "started";
        });
    }

    private void startFor(String name, int request, Intent intent) throws InterruptedException {
        settle();
        step(name, () -> {
            startActivityForResult(intent, request);
            return "started";
        });
    }

    private String add(String token, boolean launch) throws Exception {
        AccountManager manager = AccountManager.get(this);
        AccountManagerFuture<Bundle> asked = manager.addAccount("org.example.screens.type", token, null, null,
                launch ? this : null, null, null);
        Bundle result = asked.getResult(15, TimeUnit.SECONDS);
        return result.containsKey(AccountManager.KEY_INTENT) ? "screen" : text(result);
    }

    private void ask() {
        try {
            start("plain", told(screen("Screen", "")));
            say("plain_saw", next(screens, 10));
            Thread.sleep(1500);
            say("plain_life", life.toString().trim());

            startFor("answer", 7, told(screen("Screen", "answer").setData(Uri.parse("example:given"))));
            say("answer_saw", next(screens, 10));
            say("answer_result", next(results, 10));
            Thread.sleep(1000);
            say("answer_life", life.toString().trim());

            startFor("silent", 8, screen("Screen", ""));
            say("silent_result", next(results, 10));

            startFor("task", 9, told(screen("Screen", "answer").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)));
            say("task_result", next(results, 10));
            say("task_saw", next(screens, 10));

            startFor("alias", 10, told(screen("SingleScreen", "answer")));
            say("alias_result", next(results, 10));

            Context application = getApplicationContext();
            settle();
            step("application", () -> {
                application.startActivity(told(screen("Screen", "")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
                return "started";
            });
            say("application_saw", next(screens, 10));

            start("private", screen("PrivateScreen", ""));
            start("guarded", screen("GuardedScreen", ""));
            start("absent", screen("AbsentScreen", ""));
            startFor("absent_result", 11, screen("AbsentScreen", ""));
            start("hidden", new Intent().setClassName("org.example.nobody", "org.example.nobody.Screen"));
            start("package", new Intent(Intent.ACTION_MAIN).setPackage(OWNER));

            settle();
            step("launch_intent", () -> getPackageManager().getLaunchIntentForPackage(OWNER));

            settle();
            step("account_screen", () -> add("", false));
            settle();
            step("account", () -> add("", true));
            settle();
            step("account_refused", () -> add("refuse", true));
            settle();
            step("account_silent", () -> add("silent", true));
            settle();
            step("account_private", () -> add("private", true));

            startFor("crash", 12, screen("Screen", "crash"));
            say("crash_result", next(results, 10));
        } catch (Throwable failure) {
            say("broken", failure);
        }
        say("end", "done");
    }
}
