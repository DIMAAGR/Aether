package dev.aether.probes.permissionedservices;

import android.Manifest;
import android.app.Activity;
import android.app.AppOpsManager;
import android.app.Instrumentation;
import android.app.usage.UsageStatsManager;
import android.content.Context;
import android.content.pm.PackageManager;
import android.location.LocationManager;
import android.os.Bundle;
import android.os.DropBoxManager;
import android.os.Process;

/** Only observe SDK denial for this fresh package on the dedicated reference. */
public final class PermissionedServicesProbe extends Instrumentation {
    private static final String PACKAGE = "dev.aether.probes.permissionedservices";
    private static final String EXPECTED = "location=denied|dropbox=denied|usage=empty";

    @Override public void onCreate(Bundle arguments) {
        super.onCreate(arguments);
        start();
    }

    private static void require(boolean condition, String label) {
        if (!condition) throw new IllegalStateException(label);
    }

    private static void checkPermissions(Context context) {
        for (String permission : new String[] {
                Manifest.permission.ACCESS_COARSE_LOCATION,
                Manifest.permission.ACCESS_FINE_LOCATION,
                Manifest.permission.READ_LOGS,
                Manifest.permission.READ_DROPBOX_DATA,
                Manifest.permission.PACKAGE_USAGE_STATS }) {
            require(context.checkSelfPermission(permission) == PackageManager.PERMISSION_DENIED, "unexpected permission");
        }
    }

    private static int usageMode(Context context, int uid) {
        AppOpsManager ops = context.getSystemService(AppOpsManager.class);
        require(ops != null, "app ops manager");
        int mode = ops.unsafeCheckOpNoThrow(AppOpsManager.OPSTR_GET_USAGE_STATS, uid, PACKAGE);
        require(mode == AppOpsManager.MODE_DEFAULT || mode == AppOpsManager.MODE_IGNORED, "unexpected usage app op");
        return mode;
    }

    private static String location(Context context) {
        LocationManager manager = context.getSystemService(LocationManager.class);
        if (manager == null) return "missing-manager";
        try {
            manager.getLastKnownLocation(LocationManager.NETWORK_PROVIDER);
            return "returned";
        } catch (SecurityException expected) {
            return "denied";
        } catch (RuntimeException error) {
            return error.getClass().getSimpleName();
        }
    }

    private static String dropbox(Context context) {
        DropBoxManager manager = context.getSystemService(DropBoxManager.class);
        if (manager == null) return "missing-manager";
        try {
            DropBoxManager.Entry entry = manager.getNextEntry("aether.own.missing", 0L);
            if (entry != null) entry.close();
            return "returned";
        } catch (SecurityException expected) {
            return "denied";
        } catch (RuntimeException error) {
            return error.getClass().getSimpleName();
        }
    }

    private static String usage(Context context) {
        UsageStatsManager manager = context.getSystemService(UsageStatsManager.class);
        if (manager == null) return "missing-manager";
        try {
            long end = System.currentTimeMillis();
            return manager.queryUsageStats(UsageStatsManager.INTERVAL_DAILY, end - 60000, end).isEmpty()
                    ? "empty" : "nonempty";
        } catch (RuntimeException error) {
            return error.getClass().getSimpleName();
        }
    }

    private static String round(Context context) {
        return "location=" + location(context) + "|dropbox=" + dropbox(context) + "|usage=" + usage(context);
    }

    @Override public void onStart() {
        Bundle result = new Bundle();
        try {
            Context context = getTargetContext();
            int pid = Process.myPid(), uid = Process.myUid();
            require(PACKAGE.equals(context.getPackageName()) && PACKAGE.equals(context.getOpPackageName())
                    && context.getApplicationInfo().uid == uid && context.getApplicationInfo().targetSdkVersion == 35,
                    "identity");
            checkPermissions(context);
            int before = usageMode(context, uid);
            String first = round(context);
            String second = round(context);
            checkPermissions(context);
            int after = usageMode(context, uid);
            require(Process.myUid() == uid && Process.myPid() == pid, "changed identity");
            result.putString("denials", "package=" + PACKAGE + "|pid=" + pid + "|uid=" + uid
                    + "|contextUid=" + context.getApplicationInfo().uid + "|target=35|permissions=denied"
                    + "|before=" + before + "|after=" + after + "|" + first
                    + "|repeat=" + first.equals(second));
            finish(first.equals(EXPECTED) && first.equals(second) && before == after
                    ? Activity.RESULT_OK : Activity.RESULT_CANCELED, result);
        } catch (Throwable error) {
            result.putString("failure", error.getClass().getSimpleName());
            finish(Activity.RESULT_CANCELED, result);
        }
    }
}
