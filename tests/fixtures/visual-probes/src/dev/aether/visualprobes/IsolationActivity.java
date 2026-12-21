package dev.aether.visualprobes;

import android.app.Activity;
import android.os.Bundle;
import android.util.Log;
import android.view.Gravity;
import android.widget.TextView;

// Host isolation controls from the guest's own native code. One library
// issues raw Linux system calls that bypass the Bionic wrappers, as a hostile
// third-party library could; the mediation must grant no host access. The
// other contains a Darwin system call and must never become executable.
// The app's own data stays usable through Bionic.
public final class IsolationActivity extends Activity {
    private static native String probe(String data);
    private static native int darwin();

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
        try {
            System.loadLibrary("aetherdarwin");
            result += " darwin=loaded:" + darwin();
        } catch (UnsatisfiedLinkError refused) {
            result += " darwin=refused";
        }
        Log.i("AetherIsolationProbe", "isolation: " + result);
        TextView view = new TextView(this);
        view.setGravity(Gravity.CENTER);
        view.setText(result);
        view.setTextSize(20);
        setContentView(view);
    }
}
