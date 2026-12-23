package org.example.processes;

import android.app.*;
import android.content.*;
import android.os.*;
import android.os.Process;

/**
 * Uses a service, a receiver and a provider of the same app that run in
 * another process, then ends that process and waits for the service to
 * return. The same APK runs on Android and on Aether. No line has a number
 * that changes from run to run.
 */
public final class ProcessesActivity extends Activity implements ServiceConnection {
    private int connections;
    private int first;

    private Intent remote(String word) {
        return new Intent(this, RemoteService.class).putExtra("word", word);
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        getSharedPreferences("shared", 0).edit().putString("word", "kept").commit();
        ProcessesApplication.say("bound=" + bindService(remote("bind"), this, BIND_AUTO_CREATE));
    }

    @Override
    public void onServiceConnected(ComponentName name, IBinder binder) {
        Parcel data = Parcel.obtain();
        Parcel reply = Parcel.obtain();
        try {
            binder.transact(RemoteService.WHO, data, reply, 0);
            int pid = reply.readInt();
            ProcessesApplication.say("connected other=" + (pid != Process.myPid())
                    + " caller=" + (reply.readInt() == Process.myPid())
                    + " uid=" + (reply.readInt() == Process.myUid())
                    + " data=" + reply.readString()
                    + " listed=" + listed(pid)
                    + " again=" + (connections > 0 && pid != first));
            if (connections++ == 0) {
                first = pid;
                sendBroadcast(new Intent(this, RemoteReceiver.class).putExtra("word", "sent"));
                startService(remote("started"));
                new Handler(Looper.getMainLooper()).postDelayed(() -> end(binder), 1500);
            } else {
                new Handler(Looper.getMainLooper()).postDelayed(this::leave, 500);
            }
        } catch (RemoteException error) {
            ProcessesApplication.say("lost " + error);
        } finally {
            data.recycle();
            reply.recycle();
        }
    }

    private boolean listed(int pid) {
        for (ActivityManager.RunningAppProcessInfo process
                : getSystemService(ActivityManager.class).getRunningAppProcesses()) {
            if (process.pid == pid) return process.processName.equals(getPackageName() + ":remote");
        }
        return false;
    }

    private void end(IBinder binder) {
        try {
            binder.transact(RemoteService.DIE, Parcel.obtain(), null, IBinder.FLAG_ONEWAY);
        } catch (RemoteException error) {
            ProcessesApplication.say("lost " + error);
        }
    }

    private void leave() {
        unbindService(this);
        ProcessesApplication.say("stopped=" + stopService(remote("stop")));
        new Handler(Looper.getMainLooper()).postDelayed(() -> ProcessesApplication.say("done"), 500);
    }

    @Override
    public void onServiceDisconnected(ComponentName name) {
        ProcessesApplication.say("disconnected");
    }
}
