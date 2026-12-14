// A shell client of Android 15's original PackageInstaller, for AET-030/031.
// Uses the same local IntentSender as PackageManagerShellCommand. The APK
// crosses Binder as one read-only descriptor, never a host filesystem path.
import android.content.Intent;
import android.content.IntentSender;
import android.content.pm.PackageInstaller;
import android.os.ParcelFileDescriptor;
import dalvik.system.PathClassLoader;
import java.io.File;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import java.security.MessageDigest;

public final class InstallActivityProbe {
    private static final String PACKAGE = "dev.aether.activityprobe";

    private static Object result(Object receiver, String method) throws Exception {
        Method call = receiver.getClass().getDeclaredMethod(method);
        call.setAccessible(true);
        return call.invoke(receiver);
    }

    public static void main(String[] args) {
        try {
            if (args.length == 3 && args[2].equals("hosted")) {
                // AndroidRuntime registers these before main on Android.
                System.load("/system/lib64/libaether_framework_binder.so");
                System.load("/system/lib64/libaether_framework_asset_manager.so");
                System.load("/system/lib64/libaether_framework_queue.so");
                args = new String[]{"fd:" + args[0], args[1]};
            }
            install(args);
        } catch (Exception | LinkageError failure) {
            failure.printStackTrace(System.err);
            System.exit(1);
        }
    }

    private static void install(String[] args) throws Exception {
        if (args.length != 2 || !args[1].matches("[0-9a-f]{64}") || android.os.Process.myUid() != 2000) {
            throw new SecurityException("expected shell and a pinned APK");
        }
        Object manager = Class.forName("android.app.ActivityThread")
                .getMethod("getPackageManager").invoke(null);
        Object remote = Class.forName("android.content.pm.IPackageManager")
                .getMethod("getPackageInstaller").invoke(manager);
        PackageInstaller installer = PackageInstaller.class.getConstructor(
                Class.forName("android.content.pm.IPackageInstaller"), String.class,
                String.class, int.class).newInstance(remote, null, null, 0);
        ClassLoader loader = new PathClassLoader("/system/framework/services.jar",
                InstallActivityProbe.class.getClassLoader());
        Constructor<?> ctor = loader.loadClass("com.android.server.pm.PackageManagerShellCommand$LocalIntentReceiver")
                .getDeclaredConstructor();
        ctor.setAccessible(true);
        Object receiver = ctor.newInstance();
        IntentSender sender = (IntentSender) result(receiver, "getIntentSender");
        try (ParcelFileDescriptor apk = args[0].startsWith("fd:")
                ? ParcelFileDescriptor.adoptFd(Integer.parseInt(args[0].substring(3)))
                : ParcelFileDescriptor.open(
                new File(args[0]), ParcelFileDescriptor.MODE_READ_ONLY)) {
            long length = apk.getStatSize();
            if (length <= 0 || length > 1024 * 1024) throw new SecurityException("invalid size");
            byte[] bytes = new byte[(int) length];
            int offset = 0;
            while (offset < length) {
                int n = android.system.Os.pread(apk.getFileDescriptor(), bytes, offset,
                        bytes.length - offset, offset);
                if (n <= 0) throw new SecurityException("short APK");
                offset += n;
            }
            byte[] digest = MessageDigest.getInstance("SHA-256").digest(bytes);
            for (int i = 0; i < digest.length; i++) {
                if ((digest[i] & 255) != Integer.parseInt(args[1].substring(2*i, 2*i+2), 16))
                    throw new SecurityException("APK hash mismatch");
            }
            PackageInstaller.SessionParams params = new PackageInstaller.SessionParams(
                    PackageInstaller.SessionParams.MODE_FULL_INSTALL);
            params.setAppPackageName(PACKAGE);
            params.setSize(length);
            int id = installer.createSession(params);
            System.out.println("PackageInstaller session created for user 0");
            boolean committed = false;
            try (PackageInstaller.Session session = installer.openSession(id)) {
                PackageInstaller.Session.class.getMethod("write", String.class, long.class,
                        long.class, ParcelFileDescriptor.class).invoke(session, "base.apk", 0L, length, apk);
                if (!java.util.Arrays.asList(session.getNames()).contains("base.apk")) {
                    throw new IllegalStateException("PackageInstaller did not stage base.apk");
                }
                System.out.println("PackageInstaller lists base.apk");
                session.commit(sender);
                committed = true;
            } catch (Exception | LinkageError failure) {
                if (!committed) {
                    try {
                        installer.abandonSession(id);
                    } catch (RuntimeException cleanup) {
                        failure.addSuppressed(cleanup);
                    }
                }
                throw failure;
            }
            Intent response = (Intent) result(receiver, "getResult");
            int status = response.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
            if (status != PackageInstaller.STATUS_SUCCESS ||
                    !PACKAGE.equals(response.getStringExtra(PackageInstaller.EXTRA_PACKAGE_NAME))) {
                throw new IllegalStateException("installation failed, status=" + status + " "
                        + response.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
            }
            System.out.println("PackageInstaller committed " + PACKAGE);
        }
    }
}
