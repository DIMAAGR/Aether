import android.content.Context;
import android.content.pm.PackageInfo;
import android.content.res.Resources;
import dalvik.system.PathClassLoader;

/** Reference-only. Never installs the unsigned archive or changes the package manager. */
public final class ConnectivityProbe {
    static void check(Resources r, String pkg) {
        String[] names = {"bool/config_cellular_radio_timesharing_capable",
                "integer/config_networkWakeupPacketMark", "integer/config_networkWakeupPacketMask"};
        int[] ids = {0x7f020001, 0x7f040007, 0x7f040008};
        for (int i = 0; i < ids.length; i++) {
            if (!r.getResourceName(ids[i]).equals(pkg + ":" + names[i])) {
                throw new AssertionError(r.getResourceName(ids[i]));
            }
        }
        boolean capable = r.getBoolean(ids[0]);
        int mark = r.getInteger(ids[1]);
        int mask = r.getInteger(ids[2]);
        System.out.println(pkg + " timesharing=" + capable + " mark=" + mark + " mask=" + mask);
        if (!capable || mark != 0 || mask != 0) throw new AssertionError(pkg);
    }

    public static void main(String[] args) {
        try {
            android.os.Looper.prepareMainLooper();
            Class<?> at = Class.forName("android.app.ActivityThread");
            Context context = (Context) at.getMethod("getSystemContext")
                    .invoke(at.getMethod("systemMain").invoke(null));
            if (android.os.Process.myUid() != 2000) throw new AssertionError();
            ClassLoader loader = new PathClassLoader(args[0], context.getClassLoader());
            Class<?> type = loader.loadClass(
                    "android.net.connectivity.com.android.server.connectivity.ConnectivityResources");
            Object provider = type.getConstructor(Context.class).newInstance(context);
            Context resolved = (Context) type.getMethod("getResourcesContext").invoke(provider);
            if (!resolved.getApplicationInfo().sourceDir.equals(args[1])) throw new AssertionError();
            System.out.println("original discovery " + resolved.getApplicationInfo().sourceDir);
            check((Resources) type.getMethod("get").invoke(provider), "com.google.android.connectivity.resources");

            // Independent archive test. No override of the provider's discovered context.
            PackageInfo info = context.getPackageManager().getPackageArchiveInfo(args[2], 0);
            if (info == null || !"com.android.connectivity.resources".equals(info.packageName)) {
                throw new AssertionError("unexpected archive");
            }
            check(context.getPackageManager().getResourcesForApplication(info.applicationInfo), info.packageName);
        } catch (Throwable error) {
            error.printStackTrace();
            System.exit(1);
        }
        System.exit(0);
    }
}
