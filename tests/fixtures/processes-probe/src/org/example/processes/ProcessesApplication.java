package org.example.processes;

import android.app.Application;
import android.util.Log;

/** Created once in each process. */
public final class ProcessesApplication extends Application {
    static void say(String line) {
        String name = getProcessName();
        Log.i("ProcessesProbe", name.substring(name.indexOf(':') + 1) + " " + line);
    }

    @Override
    public void onCreate() {
        super.onCreate();
        say("application");
    }
}
