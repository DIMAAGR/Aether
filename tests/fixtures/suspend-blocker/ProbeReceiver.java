package dev.aether.powerprobe;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.os.PowerManager;

public final class ProbeReceiver extends BroadcastReceiver {
    private static final PowerManager.WakeLock[] locks = new PowerManager.WakeLock[2];

    @Override public void onReceive(Context context, Intent intent) {
        int slot = intent.getIntExtra("slot", -1);
        if (slot < 0 || slot >= locks.length) return;
        if (locks[slot] == null) {
            locks[slot] = context.getSystemService(PowerManager.class)
                    .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "AetherPowerProbe." + slot);
        }
        if (intent.getBooleanExtra("acquire", false)) {
            locks[slot].acquire(60000);
        } else {
            locks[slot].release();
        }
    }
}
