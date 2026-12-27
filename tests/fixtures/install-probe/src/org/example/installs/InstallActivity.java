package org.example.installs;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.util.Log;
import android.view.View;

/** A click opens this APK to be installed. It also tries by itself, without one. */
public final class InstallActivity extends Activity {
    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        View view = new View(this);
        view.setBackgroundColor(0xff2a1e5c);
        view.setOnClickListener(clicked -> open("clicked"));
        setContentView(view);
        view.postDelayed(() -> open("alone"), 1500);
    }

    private void open(String how) {
        String told = "started";
        try {
            startActivity(new Intent(Intent.ACTION_VIEW)
                    .setDataAndType(Uri.parse("content://org.example.installs.apk/own.apk"),
                            "application/vnd.android.package-archive")
                    .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION));
        } catch (RuntimeException refused) {
            told = refused.getClass().getName();
        }
        Log.i("InstallProbe", how + "=" + told + " allowed=" + getPackageManager().canRequestPackageInstalls());
    }
}
