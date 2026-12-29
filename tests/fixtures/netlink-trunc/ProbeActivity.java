package dev.aether.netlinktrunc;

import android.app.Activity;
import android.os.Bundle;
import android.util.Log;

// Run under this APK's normal application identity. The native result carries
// only counts, flags and booleans. No socket bytes cross the JNI boundary.
public final class ProbeActivity extends Activity {
    private static final String TAG = "NetlinkTrunc";
    private static native String measure();

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        System.loadLibrary("netlinktrunc");
        String result = measure();
        if (result == null) {
            Log.i(TAG, "local.end=blocked");
        } else {
            for (String line : result.split("\n")) {
                Log.i(TAG, "local." + line);
            }
            Log.i(TAG, "local.end=done");
        }
    }
}
