package dev.aether.home;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.os.Process;
import android.os.UserManager;
import android.util.Log;

/** Transient HOME contract probe. No user data, launch authority or boot signals. */
public class HomeActivity extends Activity {
    private static final String TAG = "AetherHomeProbe";

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Intent intent = getIntent();
        if (!Intent.ACTION_MAIN.equals(intent.getAction()) || !intent.hasCategory(Intent.CATEGORY_HOME)) {
            Log.i(TAG, "rejected");
            finish();
            return;
        }
        Log.i(TAG, "create uid=" + Process.myUid() + " unlocked="
                + getSystemService(UserManager.class).isUserUnlocked());
    }

    @Override protected void onStart() {
        super.onStart();
        Log.i(TAG, "start");
    }

    @Override protected void onResume() {
        super.onResume();
        Log.i(TAG, "resume");
        // Activity.performResume requires a NoDisplay target above API 22 to finish here.
        if (transientHome()) finish();
    }

    protected boolean transientHome() { return true; }

    @Override protected void onPause() {
        super.onPause();
        Log.i(TAG, "pause");
    }

    @Override protected void onStop() {
        super.onStop();
        Log.i(TAG, "stop");
    }

    @Override protected void onDestroy() {
        super.onDestroy();
        Log.i(TAG, "destroy finishing=" + isFinishing());
    }
}
