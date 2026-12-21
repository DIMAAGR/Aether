// A shell client of Android 15's original PackageInstaller, for AET-030/031.
// Uses the same local IntentSender as PackageManagerShellCommand. The APK
// crosses Binder as one read-only descriptor, never a host filesystem path.
import android.content.ComponentName;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Bundle;
import android.os.IBinder;
import android.content.IntentSender;
import android.content.pm.PackageInstaller;
import android.os.ParcelFileDescriptor;
import dalvik.system.PathClassLoader;
import java.io.File;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import java.security.MessageDigest;

public final class InstallActivityProbe {
    private static final String HOME = "dev.aether.home";
    private static final String PACKAGE = "dev.aether.activityprobe";

    private static Object result(Object receiver, String method) throws Exception {
        Method call = receiver.getClass().getDeclaredMethod(method);
        call.setAccessible(true);
        return call.invoke(receiver);
    }

    public static void main(String[] args) {
        try {
            String mode = args.length == 3 ? args[2] : "android";
            String appPackage = mode.equals("install-home") ? HOME : PACKAGE;
            // The hosted launcher selects the visual mode from the Core's
            // pinned record. The package is still checked against the
            // pinned signer and UID before any launch.
            if (mode.startsWith("visual-")) {
                appPackage = mode.substring("visual-".length());
                if (appPackage.length() > 255 || !appPackage.matches("[a-z][a-z0-9_]*(\\.[a-z][a-z0-9_]*)+")
                        || appPackage.equals(PACKAGE) || appPackage.equals(HOME)) {
                    throw new SecurityException("invalid visual package");
                }
                mode = args[0].equals("launch") ? "direct" : "hosted";
            }
            if (mode.equals("direct") || mode.equals("hosted") || mode.equals("event") || mode.equals("no-home")
                    || mode.equals("install-home") || mode.equals("transient") || mode.equals("window")) {
                // AndroidRuntime registers these before main on Android.
                System.load("/system/lib64/libaether_framework_binder.so");
                System.load("/system/lib64/libaether_framework_asset_manager.so");
                // The visual launch client makes synchronous Binder calls
                // on the shell thread. Only installation and controls need
                // the MessageQueue adapter in this process.
                if (!mode.equals("direct") || PACKAGE.equals(appPackage)) {
                    System.load("/system/lib64/libaether_framework_queue.so");
                }
                args = new String[]{args[0].equals("launch") ? "launch" : "fd:" + args[0], args[1]};
            }
            if (args.length == 2 && args[0].equals("launch")) {
                launch(args[1], mode, appPackage);
            } else {
                install(args, appPackage);
            }
            // The hosted CLI uses dalvikvm, not AppRuntime.onStarted. Its
            // native Binder pool remains attached when Java main returns.
            // Terminate only after the checked Binder result and fd cleanup.
            System.exit(0);
        } catch (Exception | LinkageError failure) {
            failure.printStackTrace(System.err);
            System.exit(1);
        }
    }

    // Keep the two original Binder proxies for this request only. Neither
    // registration nor the notification itself grants access to a package.
    private static Object acquire(String name, String type) throws Exception {
        IBinder binder = (IBinder) Class.forName("android.os.ServiceManager")
                .getMethod("waitForService", String.class).invoke(null, name);
        if (binder == null || !type.equals(binder.getInterfaceDescriptor())) {
            throw new SecurityException("unexpected Binder endpoint for " + name);
        }
        return Class.forName(type + "$Stub").getMethod("asInterface", IBinder.class)
                .invoke(null, binder);
    }

    private static void requireVisualIdentity(ActivityInfo info, ComponentName component) {
        if (info == null || info.applicationInfo == null || !info.exported || !info.enabled
                || !info.applicationInfo.enabled || info.directBootAware
                || info.applicationInfo.uid != 10009
                || !component.getPackageName().equals(info.packageName)
                || !component.getPackageName().equals(info.applicationInfo.packageName)
                || !component.getClassName().equals(info.name)) {
            throw new SecurityException("invalid visual component");
        }
    }

    private static void launch(String certificate, String mode, String pkg) throws Exception {
        if (android.os.Process.myUid() != 2000 || !certificate.matches("[0-9a-f]{64}")) {
            throw new SecurityException("expected shell and pinned certificate");
        }
        boolean prepareOnly = false;
        byte[] digest = new byte[32];
        for (int i = 0; i < digest.length; i++) {
            digest[i] = (byte) Integer.parseInt(certificate.substring(2*i, 2*i+2), 16);
        }
        boolean visual = mode.equals("direct") && !PACKAGE.equals(pkg);
        Object manager = visual ? acquire("package", "android.content.pm.IPackageManager")
                : Class.forName("android.app.ActivityThread")
                .getMethod("getPackageManager").invoke(null);
        Object activity = visual ? acquire("activity", "android.app.IActivityManager") : null;
        if (visual) System.out.println("direct: acquired package and activity");
        Class<?> pm = Class.forName("android.content.pm.IPackageManager");
        if (!(Boolean) pm.getMethod("hasSigningCertificate", String.class, byte[].class, int.class)
                .invoke(manager, pkg, digest, PackageManager.CERT_INPUT_SHA256)) {
            throw new SecurityException("unexpected installed signer");
        }
        int operation = 0;
        String target = pkg + ".ProbeActivity";
        if (visual) {
            target = new java.io.DataInputStream(System.in).readUTF();
            if (target.isEmpty()) {
                // Provisioning and the separate differential route, for the
                // SDK probe fixtures only. Every other app names its launcher.
                if (!pkg.startsWith("dev.aether.probes.")) throw new SecurityException("missing launcher");
                String suffix = pkg.substring("dev.aether.probes.".length());
                target = "dev.aether.visualprobes." + Character.toUpperCase(suffix.charAt(0))
                        + suffix.substring(1) + "Activity";
            } else {
                operation = System.in.read();
                if (operation != 1 && operation != 2) throw new SecurityException("missing catalog operation");
            }
        }
        ComponentName component = new ComponentName(pkg, target);
        ActivityInfo info;
        int preflightUid = -1;
        if (operation == 1) {
            // The declaration establishes identity, never launch eligibility.
            Method resolve = pm.getMethod("getActivityInfo", ComponentName.class, long.class, int.class);
            long flags = PackageManager.MATCH_DIRECT_BOOT_AWARE | PackageManager.MATCH_DIRECT_BOOT_UNAWARE;
            ActivityInfo declared = (ActivityInfo) resolve.invoke(manager, component, flags, 0);
            requireVisualIdentity(declared, component);
            preflightUid = declared.applicationInfo.uid;
            System.out.println("direct: signed component waiting for user");
            long start = System.nanoTime();
            if (System.in.read() != 1) throw new SecurityException("missing launch notification");
            Object unlocked = Class.forName("android.app.IActivityManager")
                    .getMethod("isUserRunning", int.class, int.class).invoke(activity, 0, 4);
            if (!Boolean.TRUE.equals(unlocked)) throw new SecurityException("user unavailable");
            System.out.println("user 0 unlocked=" + unlocked + " queries=1 waitNs=" + (System.nanoTime() - start));
            info = (ActivityInfo) resolve.invoke(manager, component, 0L, 0);
            requireVisualIdentity(info, component);
        } else {
            info = (ActivityInfo) pm.getMethod("getActivityInfo", ComponentName.class,
                    long.class, int.class).invoke(manager, component, 0L, 0);
            // Graphical preflight can run before the rest of SystemServer. Never
            // fall through to start() without the supervisor's unlock protocol.
            if (visual && info != null) throw new SecurityException("expected a locked visual component");
            if (info == null || !info.exported || !info.enabled || !info.applicationInfo.enabled
                    || !pkg.equals(info.packageName) || !component.getClassName().equals(info.name)
                    || info.applicationInfo.uid < 10000 || info.applicationInfo.uid > 19999) {
                // Diagnostic only. Explicit direct-boot flags never select a
                // component for launching or change the original eligibility test.
                ActivityInfo declared = (ActivityInfo) pm.getMethod("getActivityInfo", ComponentName.class,
                        long.class, int.class).invoke(manager, component,
                        (long) (PackageManager.MATCH_DIRECT_BOOT_AWARE | PackageManager.MATCH_DIRECT_BOOT_UNAWARE), 0);
                Object service = visual ? activity : Class.forName("android.app.ActivityManager").getMethod("getService").invoke(null);
                Method running = Class.forName("android.app.IActivityManager")
                        .getMethod("isUserRunning", int.class, int.class);
                Object unlocked = running.invoke(service, 0, 4); // ActivityManager.FLAG_AND_UNLOCKED
                if (Boolean.FALSE.equals(unlocked) && info == null && declared != null
                        && !declared.directBootAware) {
                    if (visual) {
                        preflightUid = declared.applicationInfo.uid;
                        if (!declared.exported || !declared.enabled || !declared.applicationInfo.enabled
                                || !pkg.equals(declared.packageName) || !target.equals(declared.name)
                                || preflightUid < 10000 || preflightUid > 19999) {
                            throw new SecurityException("invalid locked component");
                        }
                    }
                    boolean observeOnly = mode.equals("no-home");
                    if (mode.equals("direct")) {
                        System.out.println("direct: signed component waiting for user");
                    } else if (!observeOnly) {
                        requestSystemHome(pm, manager, mode);
                    }
                    long start = System.nanoTime();
                    // Zygote reports boot before UserController finishes unlocking.
                    // A wakeup is never authority to read CE or launch the app.
                    if (mode.equals("direct") || mode.equals("event") || mode.equals("window")) {
                        int signal = System.in.read();
                        if (operation == 2 && signal != 2) throw new SecurityException("setup cannot launch");
                        prepareOnly = mode.equals("direct") && signal == 2;
                        if (signal != 1 && !prepareOnly) throw new IllegalStateException("boot notification missing");
                    }
                    int queries = 0;
                    do {
                        unlocked = running.invoke(service, 0, 4);
                        queries++;
                        // Visual wakeup follows USER_UNLOCKED. A revoked or stale
                        // notification must fail closed, never wait for a later grant.
                        if (visual || Boolean.TRUE.equals(unlocked)) break;
                        long remaining = 45_000_000_000L - (System.nanoTime() - start);
                        if (remaining < 1_000_000L) break;
                        Thread.sleep(Math.min(remaining / 1_000_000L, Math.min(1000L, 25L << Math.min(queries, 6))));
                    } while (System.nanoTime() - start < 45_000_000_000L);
                    System.out.println("user 0 unlocked=" + unlocked + " queries=" + queries
                            + " waitNs=" + (System.nanoTime() - start));
                    if (observeOnly || (mode.equals("transient") && Boolean.FALSE.equals(unlocked))) {
                        if (!Boolean.FALSE.equals(unlocked) || pm.getMethod("getActivityInfo",
                                ComponentName.class, long.class, int.class).invoke(manager, component, 0L, 0) != null) {
                            throw new IllegalStateException("user or component became available without HOME");
                        }
                        System.out.println(mode + ": user locked and component unavailable");
                        return;
                    }
                    if (!Boolean.TRUE.equals(unlocked)) {
                        throw new IllegalStateException("user 0 still locked after HOME");
                    }
                    info = (ActivityInfo) pm.getMethod("getActivityInfo", ComponentName.class,
                            long.class, int.class).invoke(manager, component, 0L, 0);
                }
                if (info == null || !info.exported || !info.enabled || !info.applicationInfo.enabled
                        || !pkg.equals(info.packageName) || !component.getClassName().equals(info.name)
                        || info.applicationInfo.uid < 10000 || info.applicationInfo.uid > 19999) {
                    throw new SecurityException("unavailable Activity for user 0, unlocked=" + unlocked
                        + " resolved=" + (info != null) + " declared=" + (declared != null)
                        + " directBootAware=" + (declared != null && declared.directBootAware));
                }
            }
        }
        if (visual && (info.applicationInfo.uid != preflightUid
                || !(Boolean) pm.getMethod("hasSigningCertificate", String.class, byte[].class, int.class)
                        .invoke(manager, pkg, digest, PackageManager.CERT_INPUT_SHA256))) {
            throw new SecurityException("visual identity changed during unlock");
        }
        if (mode.equals("direct") && info != null && info.directBootAware) throw new IllegalStateException("unexpected Direct Boot component");
        if (mode.equals("no-home")) throw new IllegalStateException("user already ready");
        System.out.println("PackageManager resolved " + component.flattenToShortString()
                + " uid=" + info.applicationInfo.uid);
        if (prepareOnly) {
            System.out.println("direct: provisioned user without application launch");
            return;
        }
        // This private pipe is held by the supervisor. Only a fresh Core
        // decision for the resolved visual request permits dispatch to AMS.
        if (visual && (info.applicationInfo.uid != 10009 || System.in.read() != 3)) {
            throw new SecurityException("visual dispatch not admitted");
        }
        Intent intent;
        if (PACKAGE.equals(pkg)) {
            intent = new Intent(pkg + ".RUN", Uri.parse("aether-probe://activity/open"))
                    .setComponent(component).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                    .putExtra("probe", "first");
        } else {
            intent = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
                    .setComponent(component).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_NEW_DOCUMENT);
        }
        start(intent, activity);
        System.out.println("ActivityManager accepted " + component.flattenToShortString());
    }

    private static void requestSystemHome(Class<?> pm, Object manager, String mode) throws Exception {
        boolean own = mode.equals("transient") || mode.equals("window");
        ComponentName home = own ? new ComponentName(HOME, HOME + (mode.equals("window")
                ? ".WindowHomeActivity" : ".HomeActivity")) : new ComponentName("android", "com.android.internal.app.SystemUserHomeActivity");
        ActivityInfo info = (ActivityInfo) pm.getMethod("getActivityInfo", ComponentName.class,
                long.class, int.class).invoke(manager, home, 0L, 0);
        int state = (Integer) pm.getMethod("getComponentEnabledSetting", ComponentName.class,
                int.class).invoke(manager, home, 0);
        if (info == null || !info.exported || !info.directBootAware || info.applicationInfo.uid != (own ? 10010 : 1000)
                // The platform manifest disables HOME by default. PMS explicitly enables it.
                || (own && !info.enabled) || !home.getPackageName().equals(info.packageName)
                || !home.getClassName().equals(info.name) || !info.applicationInfo.enabled
                || state != (own ? PackageManager.COMPONENT_ENABLED_STATE_DEFAULT
                                 : PackageManager.COMPONENT_ENABLED_STATE_ENABLED)) {
            throw new SecurityException("SystemUserHome unavailable state=" + state + " resolved=" + (info != null));
        }
        System.out.println("PackageManager resolved " + home.flattenToShortString() + " process=" + info.processName);
        Intent intent = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME)
                .setComponent(home).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        if (mode.equals("transient")) {
            // NoDisplay must finish in resume. Require AMS acceptance and observe
            // the actual lifecycle in the supervisor, never invent a draw result.
            start(intent, null);
            System.out.println("ActivityManager accepted transient HOME");
            return;
        }
        Object atm = Class.forName("android.app.ActivityTaskManager").getMethod("getService").invoke(null);
        Method wait = Class.forName("android.app.IActivityTaskManager").getMethod(
                "startActivityAndWait", Class.forName("android.app.IApplicationThread"),
                String.class, String.class, Intent.class, String.class, IBinder.class, String.class,
                int.class, int.class, Class.forName("android.app.ProfilerInfo"), Bundle.class, int.class);
        Object result = wait.invoke(atm, null, "com.android.shell", null, intent, null,
                null, null, 0, 0, null, null, 0);
        int code = result.getClass().getField("result").getInt(result);
        boolean timeout = result.getClass().getField("timeout").getBoolean(result);
        Object who = result.getClass().getField("who").get(result);
        System.out.println("HOME WaitResult result=" + code + " timeout=" + timeout
                + " who=" + who + " totalTime=" + result.getClass().getField("totalTime").getLong(result));
        if (code != 0 || timeout || !home.equals(who) || result.getClass().getField("totalTime").getLong(result) < 0) {
            throw new IllegalStateException("HOME launch did not complete");
        }
        System.out.println(own ? "ActivityManager accepted window HOME" : "ActivityManager accepted SystemUserHome");
    }

    private static void start(Intent intent, Object acquired) throws Exception {
        Object am = acquired != null ? acquired : Class.forName("android.app.ActivityManager").getMethod("getService").invoke(null);
        Method start = Class.forName("android.app.IActivityManager").getMethod(
                "startActivityAsUserWithFeature", Class.forName("android.app.IApplicationThread"),
                String.class, String.class, Intent.class, String.class, IBinder.class, String.class,
                int.class, int.class, Class.forName("android.app.ProfilerInfo"), Bundle.class, int.class);
        int status = (Integer) start.invoke(am, null, "com.android.shell", null, intent, null,
                null, null, 0, 0, null, null, 0);
        if (status != 0) throw new IllegalStateException("startActivity returned " + status);
    }

    private static void install(String[] args, String appPackage) throws Exception {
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
            // The Core's limit for an admitted APK. Hash in blocks; the
            // PackageInstaller session reads the same descriptor.
            if (length <= 0 || length > 16 * 1024 * 1024) throw new SecurityException("invalid size");
            MessageDigest hash = MessageDigest.getInstance("SHA-256");
            byte[] block = new byte[64 * 1024];
            long offset = 0;
            while (offset < length) {
                int n = android.system.Os.pread(apk.getFileDescriptor(), block, 0,
                        (int) Math.min(block.length, length - offset), offset);
                if (n <= 0) throw new SecurityException("short APK");
                hash.update(block, 0, n);
                offset += n;
            }
            byte[] digest = hash.digest();
            for (int i = 0; i < digest.length; i++) {
                if ((digest[i] & 255) != Integer.parseInt(args[1].substring(2*i, 2*i+2), 16))
                    throw new SecurityException("APK hash mismatch");
            }
            PackageInstaller.SessionParams params = new PackageInstaller.SessionParams(
                    PackageInstaller.SessionParams.MODE_FULL_INSTALL);
            params.setAppPackageName(appPackage);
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
                    !appPackage.equals(response.getStringExtra(PackageInstaller.EXTRA_PACKAGE_NAME))) {
                throw new IllegalStateException("installation failed, status=" + status + " "
                        + response.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
            }
            System.out.println("PackageInstaller committed " + appPackage);
        }
    }
}
