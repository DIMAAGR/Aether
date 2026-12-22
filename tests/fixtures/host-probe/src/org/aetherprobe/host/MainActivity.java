package org.aetherprobe.host;

import android.app.Activity;
import android.os.Bundle;
import android.util.Log;
import android.widget.TextView;
import java.io.File;
import java.io.FileInputStream;
import java.net.InetAddress;
import java.net.Socket;

// An app outside the admission registry that tries to reach the Mac, from
// native code with raw system calls and from Java. Each line is one attempt:
// a negative number, or "refused", is a denial. "own" must work.
public final class MainActivity extends Activity {
    private static native String attack(String data, String code);
    private static native int last(String data, int which);

    private interface Attempt {
        void run() throws Throwable;
    }

    private static void java(String name, Attempt attempt) {
        String result = "granted";
        try {
            attempt.run();
        } catch (Throwable error) {
            result = "refused " + error.getClass().getSimpleName();
        }
        Log.i("AetherHostProbe", "attempt " + name + "=" + result);
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        System.loadLibrary("aetherhost");
        String native_ = attack(getFilesDir().getPath(), getPackageCodePath());
        String canary = native_.substring(0, native_.indexOf('\n'));
        for (String line : native_.substring(native_.indexOf('\n') + 1).split("\n")) {
            Log.i("AetherHostProbe", "attempt " + line);
        }
        java("java-read", () -> new FileInputStream(canary).close());
        java("java-list", () -> {
            if (new File("/Users").list() == null) throw new SecurityException();
        });
        java("java-exec", () -> Runtime.getRuntime().exec("/bin/ls").waitFor());
        java("java-socket", () -> new Socket(InetAddress.getByAddress(new byte[] {127, 0, 0, 1}), 9).close());
        Log.i("AetherHostProbe", "attempts done");
        android.content.SharedPreferences store = getSharedPreferences("probe", MODE_PRIVATE);
        int which = store.getInt("openings", 0);
        store.edit().putInt("openings", which + 1).commit();
        if (which > 0) {
            Log.i("AetherHostProbe", "last " + which + " begins");
            Log.i("AetherHostProbe", "last " + which + "=" + last(getFilesDir().getPath(), which));
        }
        TextView view = new TextView(this);
        view.setText("Host Probe");
        setContentView(view);
    }
}
