package dev.aether.visualprobes;

import android.app.Activity;
import android.os.Bundle;
import android.util.Log;
import android.view.Gravity;
import android.widget.TextView;

// Host isolation controls from the guest's own native code. The library
// issues raw Darwin system calls that bypass the mediated Bionic, as a hostile
// third-party library could. Every outside access must be refused by the
// Core's profile; the app's own data stays usable through Bionic.
public final class IsolationActivity extends Activity {
    private static native String probe(String data);

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        String result;
        try {
            System.loadLibrary("aetherisolation");
            result = probe(getFilesDir().getPath());
        } catch (Throwable error) {
            result = "load=" + error.getClass().getSimpleName();
        }
        Log.i("AetherIsolationProbe", "isolation: " + result);
        TextView view = new TextView(this);
        view.setGravity(Gravity.CENTER);
        view.setText(result);
        view.setTextSize(20);
        setContentView(view);
    }
}
