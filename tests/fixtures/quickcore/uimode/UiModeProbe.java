package dev.aether.probes.uimode;

import android.app.Activity;
import android.app.Instrumentation;
import android.app.UiModeManager;
import android.content.Context;
import android.os.Bundle;
import android.os.Process;
import android.os.UserManager;
import java.util.concurrent.atomic.AtomicInteger;

/** Observe a static UI profile through the public SDK, without changing device policy. */
public final class UiModeProbe extends Instrumentation {
    @Override public void onCreate(Bundle arguments) {
        start();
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
        UiModeManager.ContrastChangeListener first = value -> firstCallbacks.incrementAndGet();
        UiModeManager.ContrastChangeListener second = value -> secondCallbacks.incrementAndGet();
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
                + "|finalPid=" + Process.myPid() + "|finalUid=" + Process.myUid());
        finish(Activity.RESULT_OK, result);
    }
}
