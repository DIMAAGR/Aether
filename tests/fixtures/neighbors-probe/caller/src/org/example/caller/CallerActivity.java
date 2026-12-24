package org.example.caller;

import android.app.Activity;
import android.content.*;
import android.os.*;
import android.os.Process;
import android.util.Log;
import android.widget.TextView;
import java.io.InputStream;

/** Asks about the callee, uses each provider of the callee, then binds each service of the callee and says what came of it. */
public final class CallerActivity extends Activity {
    private static final String CALLEE = "org.example.callee";
    private final Handler main = new Handler(Looper.getMainLooper());
    private boolean killed;

    static void say(String text) {
        Log.i("CallerProbe", Process.myPid() + " " + text);
    }

    private final class Connection implements ServiceConnection {
        final String name;

        Connection(String name) {
            this.name = name;
        }

        @Override
        public void onServiceConnected(ComponentName component, IBinder service) {
            say(name + " connected " + component.flattenToShortString());
            try {
                if (name.equals("Open")) use(this, service);
            } catch (Exception e) {
                say(name + " failed " + e);
            }
        }

        @Override
        public void onServiceDisconnected(ComponentName component) {
            say(name + " disconnected");
        }
    }

    private void use(Connection connection, IBinder service) throws Exception {
        Parcel reply = Parcel.obtain();
        service.transact(1, Parcel.obtain(), reply, 0);
        int pid = reply.readInt();
        int uid = reply.readInt();
        int seen = reply.readInt();
        say("who other_pid=" + (pid != Process.myPid()) + " own=" + uid + " seen=" + (seen != uid)
                + " " + seen);

        Parcel data = Parcel.obtain();
        data.writeStrongBinder(new Binder() {
            @Override
            protected boolean onTransact(int code, Parcel in, Parcel out, int flags) {
                say("called back uid=" + (Binder.getCallingUid() != Process.myUid()) + " "
                        + Binder.getCallingUid());
                out.writeInt(in.readInt() * 2);
                return true;
            }
        });
        reply = Parcel.obtain();
        service.transact(2, data, reply, 0);
        say("callback answer " + reply.readInt());

        reply = Parcel.obtain();
        service.transact(3, Parcel.obtain(), reply, 0);
        try (InputStream in =
                new ParcelFileDescriptor.AutoCloseInputStream(reply.readFileDescriptor())) {
            byte[] bytes = new byte[64];
            int count = in.read(bytes);
            say("read '" + new String(bytes, 0, count) + "'");
        }
        if (!killed) {
            killed = true;
            main.postDelayed(() -> {
                say("kill");
                try {
                    service.transact(4, Parcel.obtain(), null, IBinder.FLAG_ONEWAY);
                } catch (RemoteException e) {
                    say("kill failed " + e);
                }
            }, 1000);
        } else {
            main.postDelayed(() -> {
                say("unbind");
                unbindService(connection);
            }, 1000);
        }
    }

    private void bind(String name, Intent intent) {
        try {
            say(name + " bind " + bindService(intent, new Connection(name), BIND_AUTO_CREATE));
        } catch (SecurityException e) {
            say(name + " refused");
        }
    }

    private static Intent service(String name) {
        return new Intent().setClassName(CALLEE, CALLEE + "." + name + "Service");
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        TextView text = new TextView(this);
        text.setText("Caller");
        setContentView(text);
        new Thread(() -> {
            new Packages(this).run();
            new Providers(this).run();
            main.post(this::services);
        }).start();
    }

    private void services() {
        bind("Open", new Intent("org.example.callee.OPEN").setPackage(CALLEE).putExtra("word", "hi"));
        for (String name : new String[] {"Private", "Signed", "Unasked", "Missing"}) {
            bind(name, service(name));
        }
        bind("Absent", new Intent().setClassName("org.example.absent", "org.example.absent.X"));
        bind("Hidden", new Intent().setClassName("org.example.processes", "org.example.processes.X"));
        Connection ordinary = new Connection("Ordinary");
        say("Ordinary bind " + bindService(service("Ordinary"), ordinary, BIND_AUTO_CREATE));
        main.postDelayed(() -> {
            say("Ordinary unbind");
            unbindService(ordinary);
        }, 2000);
    }
}
