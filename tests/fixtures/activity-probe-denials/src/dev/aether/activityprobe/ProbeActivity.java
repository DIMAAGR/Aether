package dev.aether.activityprobe;

import android.Manifest;
import android.app.Activity;
import android.app.AppOpsManager;
import android.app.usage.UsageStatsManager;
import android.content.pm.PackageManager;
import android.location.LocationManager;
import android.os.DropBoxManager;
import android.os.Process;
import android.content.Intent;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;

public final class ProbeActivity extends Activity {
    private static final String LOG = "AetherServicesProbe";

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
        new Thread(this::exercise, "denials-probe").start();
    }

    private boolean preflight(String phase) {
        boolean denied = true;
        for (String permission : new String[] {
                Manifest.permission.ACCESS_COARSE_LOCATION,
                Manifest.permission.ACCESS_FINE_LOCATION,
                Manifest.permission.READ_LOGS,
                Manifest.permission.READ_DROPBOX_DATA,
                Manifest.permission.PACKAGE_USAGE_STATS }) {
            denied &= checkSelfPermission(permission) == PackageManager.PERMISSION_DENIED;
        }
        AppOpsManager ops = getSystemService(AppOpsManager.class);
        int mode = ops == null ? -1 : ops.unsafeCheckOpNoThrow(AppOpsManager.OPSTR_GET_USAGE_STATS,
                Process.myUid(), getOpPackageName());
        Log.i(LOG, phase + "|denied=" + denied + "|appOp=" + mode);
        return denied && (mode == AppOpsManager.MODE_DEFAULT || mode == AppOpsManager.MODE_IGNORED);
    }

    private void location() {
        LocationManager manager = getSystemService(LocationManager.class);
        if (manager == null) throw new IllegalStateException("manager");
        try {
            manager.getLastKnownLocation(LocationManager.NETWORK_PROVIDER);
            Log.i(LOG, "location|result=returned");
        } catch (SecurityException expected) {
            Log.i(LOG, "location|result=denied");
        }
    }

    private void dropbox() {
        DropBoxManager manager = getSystemService(DropBoxManager.class);
        if (manager == null) throw new IllegalStateException("manager");
        try {
            DropBoxManager.Entry entry = manager.getNextEntry("aether.own.missing", 0L);
            if (entry != null) entry.close();
            Log.i(LOG, "dropbox|result=returned");
        } catch (SecurityException expected) {
            Log.i(LOG, "dropbox|result=denied");
        }
    }

    private void usage() {
        UsageStatsManager manager = getSystemService(UsageStatsManager.class);
        if (manager == null) throw new IllegalStateException("manager");
        long end = System.currentTimeMillis();
        boolean empty = manager.queryUsageStats(UsageStatsManager.INTERVAL_DAILY, end - 60000, end).isEmpty();
        Log.i(LOG, "usage|empty=" + empty);
    }

    private void query(String name, Runnable operation) {
        try { operation.run(); }
        catch (RuntimeException error) { Log.e(LOG, name + "|" + error.getClass().getSimpleName()); }
    }

    private void exercise() {
        try {
            if (getApplicationInfo().uid != Process.myUid() || getApplicationInfo().targetSdkVersion != 35
                    || !"dev.aether.activityprobe".equals(getOpPackageName())) {
                throw new IllegalStateException("identity");
            }
            if (preflight("permissions")) {
                for (int i = 0; i < 2; i++) {
                    query("location", this::location);
                    query("dropbox", this::dropbox);
                    query("usage", this::usage);
                }
                preflight("permissions-after");
            }
        } catch (RuntimeException error) {
            Log.e(LOG, "preflight|" + error.getClass().getSimpleName());
        } finally {
            if (!new Handler(Looper.getMainLooper()).post(this::finish)) {
                throw new IllegalStateException("main looper rejected finish");
            }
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
