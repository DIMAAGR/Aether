package dev.aether.activityprobe;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;

public final class ProbeActivity extends Activity {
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
