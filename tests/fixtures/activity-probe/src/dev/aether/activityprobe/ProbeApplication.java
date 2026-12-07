package dev.aether.activityprobe;

import android.app.Application;
import android.os.Build;
import android.util.Log;

public final class ProbeApplication extends Application {
    static final String TAG = "AetherActivityProbe";

    @Override
    public void onCreate() {
        super.onCreate();
        Log.i(TAG, "application package=" + getApplicationContext().getPackageName()
                + " resource=" + getResources().getText(R.string.oracle)
                + " sdk=" + Build.VERSION.SDK_INT);
    }
}
