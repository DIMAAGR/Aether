package dev.aether.probes.notification;

import android.Manifest;
import android.app.Activity;
import android.app.Instrumentation;
import android.app.NotificationManager;
import android.content.Context;
import android.content.pm.PackageManager;
import android.os.Bundle;
import android.os.Process;

/** Read-only public SDK queries for a fresh, ungranted own package. */
public final class NotificationProbe extends Instrumentation {
    private static final String PACKAGE = "dev.aether.probes.notification";
    private static final String CHANNEL = "aether.own.missing";

    @Override public void onCreate(Bundle arguments) {
        super.onCreate(arguments);
        start();
    }

    private static void require(boolean condition, String label) {
        if (!condition) throw new IllegalStateException(label);
    }

    private static void verify(Context context, NotificationManager manager) {
        require(context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                == PackageManager.PERMISSION_DENIED, "permission");
        require(!manager.areNotificationsEnabled(), "enabled");
        require(manager.getImportance() == NotificationManager.IMPORTANCE_NONE, "importance");
        require(manager.getNotificationChannel(CHANNEL) == null, "absent channel");
        require(manager.getNotificationChannels().isEmpty(), "empty list");
    }

    @Override public void onStart() {
        Bundle result = new Bundle();
        try {
            Context context = getTargetContext();
            int pid = Process.myPid(), uid = Process.myUid();
            require(PACKAGE.equals(context.getPackageName()) && PACKAGE.equals(context.getOpPackageName())
                    && context.getApplicationInfo().uid == uid && context.getApplicationInfo().targetSdkVersion == 35,
                    "identity");
            NotificationManager manager = context.getSystemService(NotificationManager.class);
            require(manager != null, "manager");
            verify(context, manager);
            verify(context, manager);
            require(context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                    == PackageManager.PERMISSION_DENIED && Process.myPid() == pid && Process.myUid() == uid,
                    "unchanged permission and identity");
            result.putString("notification", "package=" + PACKAGE + "|pid=" + pid + "|uid=" + uid
                    + "|contextUid=" + context.getApplicationInfo().uid + "|target=35|permission=-1|enabled=false"
                    + "|importance=0|channel=absent|channels=0|repeated=true");
            finish(Activity.RESULT_OK, result);
        } catch (Throwable error) {
            result.putString("failure", error.toString());
            finish(Activity.RESULT_CANCELED, result);
        }
    }
}
