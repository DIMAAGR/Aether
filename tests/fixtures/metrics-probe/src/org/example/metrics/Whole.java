package org.example.metrics;

import android.app.Application;
import android.content.Context;
import android.content.res.Configuration;
import android.content.res.Resources;
import android.util.DisplayMetrics;
import android.util.Log;

/** Says how large the app is, by each way an app asks. */
public final class Whole extends Application {
    static String say(String when, Context context) {
        Resources r = context.getResources();
        DisplayMetrics m = r.getDisplayMetrics();
        Configuration c = r.getConfiguration();
        String line = when + ": " + m.widthPixels + "x" + m.heightPixels + " px, " + c.screenWidthDp + "x"
                + c.screenHeightDp + " dp, orientation " + c.orientation;
        Log.i("MetricsProbe", line);
        return line;
    }

    @Override
    public void onCreate() {
        super.onCreate();
        say("application at start", this);
    }

    @Override
    public void onConfigurationChanged(Configuration config) {
        super.onConfigurationChanged(config);
        say("application changed", this);
    }
}
