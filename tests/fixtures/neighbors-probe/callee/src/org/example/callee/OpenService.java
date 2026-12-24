package org.example.callee;

import android.app.Service;
import android.content.Intent;
import android.os.*;
import android.os.Process;
import android.util.Log;
import java.io.IOException;
import java.io.OutputStream;

/** Every service of this app does the same. Only the manifest differs. */
public class OpenService extends Service {
    static final int WHO = 1;
    static final int CALL_BACK = 2;
    static final int PIPE = 3;
    static final int DIE = 4;

    static void say(String text) {
        Log.i("CalleeProbe", Process.myPid() + " " + text);
    }

    private void tell(String text) {
        say(getClass().getSimpleName() + " " + text);
    }

    @Override
    public void onCreate() {
        tell("create");
    }

    @Override
    public IBinder onBind(Intent intent) {
        tell("bind " + intent.getAction() + " " + intent.getStringExtra("word"));
        return new Binder() {
            @Override
            protected boolean onTransact(int code, Parcel data, Parcel reply, int flags)
                    throws RemoteException {
                switch (code) {
                    case WHO:
                        // Who calls is seen since then, without <queries>.
                        String[] names = getPackageManager().getPackagesForUid(Binder.getCallingUid());
                        tell("called by " + (names == null ? null : String.join(",", names)));
                        reply.writeInt(Process.myPid());
                        reply.writeInt(Process.myUid());
                        reply.writeInt(Binder.getCallingUid());
                        return true;
                    case CALL_BACK:
                        IBinder other = data.readStrongBinder();
                        Parcel question = Parcel.obtain();
                        Parcel answer = Parcel.obtain();
                        question.writeInt(20);
                        other.transact(1, question, answer, 0);
                        reply.writeInt(answer.readInt() + 1);
                        return true;
                    case PIPE:
                        try {
                            ParcelFileDescriptor[] pipe = ParcelFileDescriptor.createPipe();
                            reply.writeFileDescriptor(pipe[0].getFileDescriptor());
                            pipe[0].close();
                            try (OutputStream out =
                                    new ParcelFileDescriptor.AutoCloseOutputStream(pipe[1])) {
                                out.write("through a pipe".getBytes());
                            }
                        } catch (IOException e) {
                            throw new RemoteException(e.toString());
                        }
                        return true;
                    case DIE:
                        Process.killProcess(Process.myPid());
                        return true;
                    default:
                        return super.onTransact(code, data, reply, flags);
                }
            }
        };
    }

    @Override
    public boolean onUnbind(Intent intent) {
        tell("unbind");
        return false;
    }

    @Override
    public void onDestroy() {
        tell("destroy");
    }
}
