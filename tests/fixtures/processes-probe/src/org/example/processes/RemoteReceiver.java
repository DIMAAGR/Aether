package org.example.processes;

import android.content.*;

public final class RemoteReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        ProcessesApplication.say("receiver " + intent.getStringExtra("word"));
    }
}
