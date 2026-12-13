import android.net.TrafficStats;
import android.os.Process;
import java.io.DataInputStream;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;

// Reference-only observation. UID counters may include other shell work and
// cached samples. Never treat a zero delta as proof of a working collector.
public final class TrafficProbe {
    static void sample(String phase) {
        int uid = Process.myUid();
        System.out.println(phase + " uid=" + uid + " uidTx=" + TrafficStats.getUidTxBytes(uid)
                + " uidRx=" + TrafficStats.getUidRxBytes(uid)
                + " totalTx=" + TrafficStats.getTotalTxBytes()
                + " totalRx=" + TrafficStats.getTotalRxBytes());
    }

    static void transfer(Socket from, Socket to, int count) throws Exception {
        to.setSoTimeout(3000);
        from.getOutputStream().write(new byte[count]);
        new DataInputStream(to.getInputStream()).readFully(new byte[count]);
    }

    public static void main(String[] args) {
        try {
            measure();
        } catch (Throwable error) {
            error.printStackTrace(System.err);
            System.exit(1);
        }
    }

    static void measure() throws Exception {
        // app_process does not run ActivityThread.handleBindApplication.
        android.os.Looper.prepareMainLooper();
        Class<?> activityThread = Class.forName("android.app.ActivityThread");
        Object thread = activityThread.getMethod("systemMain").invoke(null);
        android.content.Context context = (android.content.Context)
                activityThread.getMethod("getSystemContext").invoke(thread);
        TrafficStats.class.getMethod("init", android.content.Context.class).invoke(null, context);
        if (Process.myUid() != 2000) throw new AssertionError("expected shell identity");
        InetAddress local = InetAddress.getByName("127.0.0.1");
        try (ServerSocket listener = new ServerSocket(0, 2, local);
             Socket a = new Socket(local, listener.getLocalPort());
             Socket peer = listener.accept();
             Socket b = new Socket(local, listener.getLocalPort());
             Socket second = listener.accept()) {
            sample("connected");
            transfer(a, peer, 4096);
            transfer(peer, a, 1024);
            transfer(b, second, 8192);
            sample("transferred");
        }
        sample("closed");
    }
}
