package org.example.splits;

import android.app.Activity;
import android.content.SharedPreferences;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageInfo;
import android.content.res.Configuration;
import android.os.Bundle;
import android.util.Log;
import android.widget.TextView;
import java.io.File;
import java.util.Arrays;
import java.util.Locale;

/** Shows what an app that comes in several APKs sees of its own parts. */
public final class SplitsActivity extends Activity {
    private static native int answer();

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        StringBuilder text = new StringBuilder();
        try {
            ApplicationInfo app = getApplicationInfo();
            PackageInfo info = getPackageManager().getPackageInfo(getPackageName(), 0);
            // The first version that ran, which an update must not forget.
            SharedPreferences kept = getSharedPreferences("kept", MODE_PRIVATE);
            if (!kept.contains("first")) kept.edit().putLong("first", info.getLongVersionCode()).commit();
            row(text, "version", info.getLongVersionCode() + " since " + kept.getLong("first", -1));
            row(text, "updated", String.valueOf(info.lastUpdateTime > info.firstInstallTime));
            row(text, "names", Arrays.toString(app.splitNames));
            row(text, "package", Arrays.toString(info.splitNames) + Arrays.toString(info.splitRevisionCodes));
            for (String path : app.splitSourceDirs) {
                File file = new File(path);
                row(text, "file", file.getName() + " " + file.canRead() + " " + (file.length() > 0));
                row(text, "beside", String.valueOf(file.getParent().equals(new File(app.sourceDir).getParent())));
            }
        } catch (Exception error) {
            row(text, "error", error.toString());
        }
        Configuration portuguese = new Configuration(getResources().getConfiguration());
        portuguese.setLocale(Locale.forLanguageTag("pt"));
        row(text, "pt", createConfigurationContext(portuguese).getString(R.string.hello));
        try {
            System.loadLibrary("splits");
            row(text, "native", String.valueOf(answer()));
        } catch (UnsatisfiedLinkError error) {
            row(text, "native", error.toString());
        }
        TextView view = new TextView(this);
        view.setTextSize(18);
        view.setPadding(32, 96, 32, 32);
        view.setText(text);
        setContentView(view);
    }

    private static void row(StringBuilder text, String name, String value) {
        Log.i("SplitsProbe", name + "=" + value);
        text.append(name).append(": ").append(value).append('\n');
    }
}
