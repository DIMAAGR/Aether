package dev.aether.probes.uimode;

import android.app.Activity;
import android.app.Instrumentation;
import android.app.UiModeManager;
import android.content.Context;
import android.os.Bundle;
import android.os.Process;
import android.os.UserManager;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

/** Observe a static UI profile through the public SDK, without changing device policy. */
public final class UiModeProbe extends Instrumentation {
    private Float cycleTarget;

    @Override public void onCreate(Bundle arguments) {
        if (arguments != null && "cycle".equals(arguments.getString("mode"))) {
            cycleTarget = Float.valueOf(arguments.getString("target"));
            if (cycleTarget != 0.5f && cycleTarget != -0.5f) {
                throw new IllegalArgumentException("unexpected reference contrast");
            }
        }
        start();
    }

    private void contrastStage(String stage) {
        Bundle status = new Bundle();
        status.putString("contrastStage", stage);
        sendStatus(1, status);
    }

    @Override public void onStart() {
        Context context = getTargetContext();
        UserManager user = context.getSystemService(UserManager.class);
        int pid = Process.myPid();
        int uid = Process.myUid();
        int contextUid = context.getApplicationInfo().uid;
        UiModeManager named = (UiModeManager) context.getSystemService(Context.UI_MODE_SERVICE);
        UiModeManager typed = context.getSystemService(UiModeManager.class);
        Bundle result = new Bundle();
        if (named == null || named != typed || user == null || !user.isUserUnlocked()) {
            result.putString("uimode", "setup_failed");
            finish(Activity.RESULT_CANCELED, result);
            return;
        }
        int configuration = context.getResources().getConfiguration().uiMode;
        int mode = typed.getCurrentModeType();
        int night = typed.getNightMode();
        int contrast = Float.floatToRawIntBits(typed.getContrast());
        AtomicInteger firstCallbacks = new AtomicInteger();
        AtomicInteger secondCallbacks = new AtomicInteger();
        AtomicInteger callbackBits = new AtomicInteger();
        CountDownLatch changed = new CountDownLatch(1);
        UiModeManager.ContrastChangeListener first = value -> firstCallbacks.incrementAndGet();
        UiModeManager.ContrastChangeListener second = value -> {
            callbackBits.set(Float.floatToRawIntBits(value));
            secondCallbacks.incrementAndGet();
            changed.countDown();
        };
        typed.addContrastChangeListener(Runnable::run, second);
        try {
            typed.addContrastChangeListener(Runnable::run, first);
            try {
                // Both registrations are process-local. Leave the system profile untouched.
                if (typed.getCurrentModeType() != mode) {
                    throw new IllegalStateException("UI mode changed during listener registration");
                }
            } finally {
                typed.removeContrastChangeListener(first);
            }
            if (cycleTarget != null) {
                int targetBits = Float.floatToRawIntBits(cycleTarget);
                if (contrast == targetBits) {
                    throw new IllegalStateException("contrast target already active");
                }
                contrastStage("ready");
                try {
                    if (!changed.await(10, TimeUnit.SECONDS)
                            || callbackBits.get() != targetBits
                            || Float.floatToRawIntBits(typed.getContrast()) != targetBits) {
                        throw new IllegalStateException("contrast change was not delivered");
                    }
                    contrastStage("changed");
                    Thread.sleep(3000);
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                    throw new IllegalStateException("contrast cycle interrupted", e);
                }
            }
        } finally {
            typed.removeContrastChangeListener(second);
        }
        int finalConfiguration = context.getResources().getConfiguration().uiMode;
        result.putString("uimode", "package=" + context.getPackageName()
                + "|pid=" + pid + "|uid=" + uid + "|contextUid=" + contextUid
                + "|unlocked=" + user.isUserUnlocked() + "|sameManager=" + (named == typed)
                + "|configuration=" + configuration + "|mode=" + mode + "|night=" + night
                + "|contrastBits=" + Integer.toUnsignedLong(contrast)
                + "|firstCallbacks=" + firstCallbacks.get() + "|secondCallbacks=" + secondCallbacks.get()
                + "|finalConfiguration=" + finalConfiguration + "|finalMode=" + typed.getCurrentModeType()
                + "|finalNight=" + typed.getNightMode()
                + "|finalContrastBits=" + Integer.toUnsignedLong(Float.floatToRawIntBits(typed.getContrast()))
                + "|finalPid=" + Process.myPid() + "|finalUid=" + Process.myUid()
                + (cycleTarget == null ? "" : "|targetBits=" + Integer.toUnsignedLong(Float.floatToRawIntBits(cycleTarget))
                + "|callbackBits=" + Integer.toUnsignedLong(callbackBits.get())));
        finish(Activity.RESULT_OK, result);
    }
}
