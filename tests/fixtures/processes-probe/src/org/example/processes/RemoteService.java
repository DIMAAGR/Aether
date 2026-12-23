package org.example.processes;

import android.app.Service;
import android.content.Intent;
import android.os.*;
import android.os.Process;

public final class RemoteService extends Service {
    static final int WHO = 1;
    static final int DIE = 2;

    @Override
    public void onCreate() {
        ProcessesApplication.say("create");
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int id) {
        ProcessesApplication.say("start " + (intent == null ? null : intent.getStringExtra("word")));
        return START_STICKY;
    }

    @Override
    public IBinder onBind(Intent intent) {
        ProcessesApplication.say("bind");
        return new Binder() {
            @Override
            protected boolean onTransact(int code, Parcel data, Parcel reply, int flags)
                    throws RemoteException {
                if (code == DIE) Process.killProcess(Process.myPid());
                if (code != WHO) return super.onTransact(code, data, reply, flags);
                reply.writeInt(Process.myPid());
                reply.writeInt(Binder.getCallingPid());
                reply.writeInt(Binder.getCallingUid());
                reply.writeString(getSharedPreferences("shared", 0).getString("word", null));
                return true;
            }
        };
    }

    @Override
    public boolean onUnbind(Intent intent) {
        ProcessesApplication.say("unbind");
        return false;
    }

    @Override
    public void onDestroy() {
        ProcessesApplication.say("destroy");
    }
}
