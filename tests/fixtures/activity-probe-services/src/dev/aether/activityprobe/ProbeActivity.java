package dev.aether.activityprobe;

import android.Manifest;
import android.app.Activity;
import android.app.NotificationManager;
import android.app.SearchManager;
import android.app.UiModeManager;
import android.os.PowerManager;
import android.view.textclassifier.TextClassificationManager;
import android.view.textclassifier.TextClassifier;
import android.view.textclassifier.TextSelection;
import android.content.Intent;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;

public final class ProbeActivity extends Activity {
    private static final String SERVICES = "AetherServicesProbe";

    private void event(String name) {
        Log.i(ProbeApplication.TAG, name);
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Intent intent = getIntent();
        boolean contextMatches = getApplication() instanceof ProbeApplication
                && getApplicationContext() == getApplication();
        if (!contextMatches) throw new AssertionError("application context");
        event("create action=" + intent.getAction() + " data=" + intent.getDataString()
                + " value=" + intent.getStringExtra("probe") + " context=" + contextMatches);
    }

    @Override
    protected void onStart() {
        super.onStart();
        event("start");
    }

    @Override
    protected void onResume() {
        super.onResume();
        event("resume");
        new Thread(this::exercise, "services-probe").start();
    }

    private void query(String name, java.util.function.Supplier<String> operation) {
        try { Log.i(SERVICES, name + "|" + operation.get()); }
        catch (RuntimeException error) { Log.e(SERVICES, name + "|" + error.getClass().getSimpleName()); }
    }

    private void exercise() {
        query("notification", () -> {
            NotificationManager manager = getSystemService(NotificationManager.class);
            if (manager == null) throw new IllegalStateException("manager");
            return "permission=" + checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                    + "|enabled=" + manager.areNotificationsEnabled() + "|importance=" + manager.getImportance()
                    + "|absent=" + (manager.getNotificationChannel("aether.own.missing") == null)
                    + "|channels=" + manager.getNotificationChannels().size();
        });
        query("uimode", () -> {
            UiModeManager manager = getSystemService(UiModeManager.class);
            if (manager == null) throw new IllegalStateException("manager");
            return "type=" + manager.getCurrentModeType() + "|night=" + manager.getNightMode()
                    + "|contrast=" + manager.getContrast() + "|configuration=" + getResources().getConfiguration().uiMode;
        });
        query("search", () -> {
            SearchManager manager = getSystemService(SearchManager.class);
            if (manager == null) throw new IllegalStateException("manager");
            return "absent=" + (manager.getSearchableInfo(getComponentName()) == null);
        });
        query("power", () -> {
            PowerManager manager = getSystemService(PowerManager.class);
            if (manager == null) throw new IllegalStateException("manager");
            return "save=" + manager.isPowerSaveMode() + "|locationMode=" + manager.getLocationPowerSaveMode();
        });
        query("text", () -> {
            TextClassificationManager manager = getSystemService(TextClassificationManager.class);
            if (manager == null) throw new IllegalStateException("manager");
            boolean original = manager.getTextClassifier() == TextClassifier.NO_OP;
            boolean selected;
            manager.setTextClassifier(TextClassifier.NO_OP);
            try {
                TextClassifier local = manager.getTextClassifier();
                TextSelection selection = local.suggestSelection(new TextSelection.Request.Builder("alpha beta", 0, 5).build());
                selected = local == TextClassifier.NO_OP && selection.getSelectionStartIndex() == 0
                        && selection.getSelectionEndIndex() == 5 && selection.getEntityCount() == 0;
            } finally {
                manager.setTextClassifier(null);
            }
            return "defaultNoOp=" + original + "|selection=" + selected
                    + "|restored=" + ((manager.getTextClassifier() == TextClassifier.NO_OP) == original);
        });
        if (!new Handler(Looper.getMainLooper()).post(this::finish)) {
            throw new IllegalStateException("main looper rejected finish");
        }
    }

    @Override
    protected void onPause() {
        super.onPause();
        event("pause");
    }

    @Override
    protected void onStop() {
        super.onStop();
        event("stop");
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        event("destroy finishing=" + isFinishing());
    }
}
