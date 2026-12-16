import android.os.Handler;
import android.os.Looper;
import java.lang.reflect.Field;
import java.lang.reflect.Method;

// Android 15 r1 differential only. The owner of the boot transition remains
// ActivityTaskSupervisor. No ActivityRecord, idle reply or display is fabricated.
public final class HeadlessServer {
    private static Object read(Object owner, String name) throws Exception {
        Field field = owner.getClass().getDeclaredField(name);
        field.setAccessible(true);
        return field.get(owner);
    }

    private static Object call(Object owner, String name) throws Exception {
        Method method = owner.getClass().getDeclaredMethod(name);
        method.setAccessible(true);
        return method.invoke(owner);
    }

    private static int checkFirewall(Object tasks, String pkg) throws Exception {
        String component = pkg + ".ProbeActivity";
        if (!pkg.equals("dev.aether.activityprobe")) {
            String suffix = pkg.substring("dev.aether.probes.".length());
            component = "dev.aether.visualprobes." + Character.toUpperCase(suffix.charAt(0))
                    + suffix.substring(1) + "Activity";
        }
        Object pm = Class.forName("android.app.ActivityThread").getMethod("getPackageManager").invoke(null);
        android.content.pm.ApplicationInfo app = (android.content.pm.ApplicationInfo)
                Class.forName("android.content.pm.IPackageManager")
                        .getMethod("getApplicationInfo", String.class, long.class, int.class)
                        .invoke(pm, pkg, (long) (android.content.pm.PackageManager.MATCH_DIRECT_BOOT_AWARE
                                | android.content.pm.PackageManager.MATCH_DIRECT_BOOT_UNAWARE), 0);
        if (app == null || app.uid != 10009 || !pkg.equals(app.packageName)) {
            throw new SecurityException("unexpected fixture identity");
        }
        Object firewall = read(tasks, "mIntentFirewall");
        Method check = firewall.getClass().getMethod("checkStartActivity", android.content.Intent.class,
                int.class, int.class, String.class, android.content.pm.ApplicationInfo.class);
        for (String action : new String[]{"RUN", "DENIED"}) {
            android.content.Intent intent = new android.content.Intent(action.equals("DENIED")
                    ? "dev.aether.activityprobe.DENIED" : pkg + ".RUN")
                    .setClassName(pkg, component);
            boolean allowed = (boolean) check.invoke(firewall, intent, android.os.Process.myUid(),
                    android.os.Process.myPid(), null, app);
            if (allowed != action.equals("RUN")) throw new SecurityException("firewall " + action);
        }
        System.out.println("headless: firewall RUN allowed DENIED blocked uid=" + app.uid);
        return app.uid;
    }

    private static void checkDisplay(Object root, int uid) throws Exception {
        Object display = call(root, "getDefaultDisplay");
        Method access = display.getClass().getDeclaredMethod("hasAccess", int.class);
        access.setAccessible(true);
        android.util.DisplayMetrics metrics = (android.util.DisplayMetrics) call(display, "getDisplayMetrics");
        android.content.Context ui = (android.content.Context) call(display, "getDisplayUiContext");
        if ((int) call(display, "getDisplayId") != 0 || !(boolean) call(display, "isTrusted")
                || (boolean) call(display, "isPrivate") || !(boolean) access.invoke(display, uid)
                || metrics.widthPixels != 1080 || metrics.heightPixels != 2400 || metrics.densityDpi != 420
                || ui.getDisplay().getDisplayId() != 0 || ui.getResources().getConfiguration().densityDpi != 420
                || ui.getString(android.R.string.ok).isEmpty()) {
            throw new IllegalStateException("unexpected display " + metrics + " " + ui.getResources().getConfiguration());
        }
        System.out.println("headless: display 0 trusted public access=" + uid + " 1080x2400 420dpi resources");
    }

    private static boolean onIdle(String pkg) {
        try {
            if (Looper.myLooper() != Looper.getMainLooper() || android.os.Process.myUid() != 1000) {
                throw new IllegalStateException("not SystemServer main");
            }
            Method parent = Class.forName("com.android.internal.os.ZygoteInit")
                    .getDeclaredMethod("getOrCreateSystemServerClassLoader");
            parent.setAccessible(true);
            ClassLoader loader = (ClassLoader) parent.invoke(null);
            Class<?> services = Class.forName("com.android.server.LocalServices", false, loader);
            Class<?> type = Class.forName("com.android.server.SystemServiceManager", false, loader);
            Object manager = services.getMethod("getService", Class.class).invoke(null, type);
            Object tasks = Class.forName("android.os.ServiceManager")
                    .getMethod("getService", String.class).invoke(null, "activity_task");
            if ((int) read(manager, "mCurrentPhase") != 600 || tasks == null
                    || !tasks.getClass().getName().equals("com.android.server.wm.ActivityTaskManagerService")) {
                throw new IllegalStateException("services not ready for headless idle");
            }
            int uid = checkFirewall(tasks, pkg);
            synchronized (read(tasks, "mGlobalLock")) {
                Object root = read(tasks, "mRootWindowContainer");
                checkDisplay(root, uid);
                if (!(boolean) call(tasks, "isBooting") || (boolean) call(tasks, "isBooted")
                        || call(root, "getTopResumedActivity") != null
                        || !(boolean) call(root, "allResumedActivitiesIdle")) {
                    throw new IllegalStateException("unexpected task state");
                }
                System.out.println("headless: main idle, phase 600, no resumed activity");
                call(read(tasks, "mTaskSupervisor"), "checkFinishBootingLocked");
            }
        } catch (Exception error) {
            error.printStackTrace(System.err);
        }
        return false;
    }

    private static void storageReady(Object storage, int request) {
        try {
            // H_SYSTEM_READY was posted in phase 550. The same queue must
            // be available to run H_BOOT_COMPLETED (volume reset) before
            // UserController can safely begin using protected storage.
            if (!(boolean) read(storage, "mDaemonConnected") || read(storage, "mVold") == null
                    || (boolean) read(storage, "mBootCompleted")) {
                throw new IllegalStateException("storage disconnected or already booted");
            }
            // Inspect only the already prepared inventory from configureTranscoding.
            // Never initialize a codec list just to collect evidence.
            Class<?> codecs = Class.forName("android.media.MediaCodecList", false, null);
            for (String name : new String[]{"sRegularCodecInfos", "sAllCodecInfos"}) {
                Field field = codecs.getDeclaredField(name);
                field.setAccessible(true);
                android.media.MediaCodecInfo[] infos = (android.media.MediaCodecInfo[]) field.get(null);
                if (infos == null) throw new IllegalStateException("missing storage codec inventory");
                System.out.println("headless: " + name + "=" + infos.length);
                for (android.media.MediaCodecInfo info : infos) {
                    System.out.println("headless: codec " + info.getName() + " " + info.isEncoder()
                            + " " + java.util.Arrays.toString(info.getSupportedTypes()));
                }
            }
            System.out.println("headless: storage handler ready with vold");
            if (request == 2) return;  // The diagnostic HOME owns the idle transition.
            final String pkg;
            switch (request) {
                case 1: case 3: pkg = "dev.aether.activityprobe"; break;
                case 5: pkg = "dev.aether.probes.hello"; break;
                case 6: pkg = "dev.aether.probes.counter"; break;
                case 7: pkg = "dev.aether.probes.input"; break;
                case 8: pkg = "dev.aether.probes.layout"; break;
                default: throw new SecurityException("unexpected fixture selector");
            }
            Looper main = Looper.getMainLooper();
            if (main == null || !new Handler(main).post(() ->
                    Looper.myQueue().addIdleHandler(() -> onIdle(pkg)))) {
                throw new IllegalStateException("no main queue");
            }
        } catch (Exception error) {
            error.printStackTrace(System.err);
        }
    }

    public static void main(String[] args) throws Exception {
        Thread listener = new Thread(() -> {
            try {
                // One private command from the supervisor for direct idle or
                // the storage barrier alone. It cannot grant storage or start an Activity.
                int request = System.in.read();
                if (request < 1 || request == 4 || request > 8) return;
                Object storage = Class.forName("android.os.ServiceManager")
                        .getMethod("getService", String.class).invoke(null, "mount");
                if (storage == null || !storage.getClass().getName().equals(
                        "com.android.server.StorageManagerService")
                        || !((Handler) read(storage, "mHandler")).post(() -> storageReady(storage, request))) {
                    throw new IllegalStateException("no local storage handler");
                }
                // Fault control on a disposable environment only. Request the
                // upstream handler reset after the real unlock and app cycle.
                if (request == 3 && System.in.read() == 4) {
                    Object local = read(storage, "mStorageManagerInternal");
                    Method reset = local.getClass().getDeclaredMethod("resetUser", int.class);
                    reset.setAccessible(true);
                    reset.invoke(local, 0);
                }
            } catch (Exception error) {
                error.printStackTrace(System.err);
            }
        }, "aether-idle-request");
        listener.start();
        FrameworkProbe.main(args);
    }
}
