import android.content.res.AssetManager;
import android.content.res.Configuration;
import android.content.res.Resources;
import android.content.res.XmlResourceParser;
import android.os.Binder;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.os.MessageQueue;
import android.os.Parcel;
import android.os.SystemClock;
import android.util.DisplayMetrics;
import dalvik.system.PathClassLoader;
import java.io.IOException;
import java.io.BufferedReader;
import java.io.FileReader;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.Arrays;

public final class FrameworkProbe {
    private static boolean canonicalRuntimeLoaded;

    // Called once by the canonical launcher, before Process registration and
    // before either Java main. Keep the same caller and loader as the previous
    // System.load in main, without crossing the linker's namespace boundary.
    private static void loadCanonicalRuntime() {
        if (canonicalRuntimeLoaded) throw new IllegalStateException("canonical runtime already loaded");
        System.load("/system/lib64/libaether_framework_binder.so");
        canonicalRuntimeLoaded = true;
    }

    private static void checkCrypto() throws Exception {
        MessageDigest digest = MessageDigest.getInstance("SHA-256");
        if (!"AndroidOpenSSL".equals(digest.getProvider().getName())) {
            throw new AssertionError("unexpected JCA digest provider: " + digest.getProvider());
        }
        byte[] expected = {
            (byte) 0xba, 0x78, 0x16, (byte) 0xbf, (byte) 0x8f, 0x01, (byte) 0xcf, (byte) 0xea,
            0x41, 0x41, 0x40, (byte) 0xde, 0x5d, (byte) 0xae, 0x22, 0x23,
            (byte) 0xb0, 0x03, 0x61, (byte) 0xa3, (byte) 0x96, 0x17, 0x7a, (byte) 0x9c,
            (byte) 0xb4, 0x10, (byte) 0xff, 0x61, (byte) 0xf2, 0x00, 0x15, (byte) 0xad,
        };
        if (!Arrays.equals(expected, digest.digest("abc".getBytes(StandardCharsets.US_ASCII)))) {
            throw new AssertionError("Conscrypt SHA-256 vector diverged");
        }
        System.out.println("framework: Conscrypt matched the SHA-256 vector");
    }

    private static void checkProcessName() throws Exception {
        Method setName = resolve("android.os.Process").getMethod("setArgV0", String.class);
        setName.invoke(null, "dev.aether.activityprobe");
        try (BufferedReader stat = new BufferedReader(new FileReader("/proc/self/stat"))) {
            if (!stat.readLine().contains(" (r.activityprobe) ")) {
                throw new AssertionError("process comm diverged from Android's 15-byte suffix");
            }
        }
        System.out.println("framework: Process.setArgV0 set the guest task name");
    }

    private static ClassLoader checkServerClasses(String path) throws Exception {
        return checkServerClasses(new PathClassLoader(path, Object.class.getClassLoader()));
    }

    private static ClassLoader prefetchServerClasses(String path, String standalone, boolean canonical) throws Exception {
        if (!canonical) System.load("/system/lib64/libaether_classloader.so");
        if (!path.equals(System.getenv("SYSTEMSERVERCLASSPATH"))
                || !standalone.equals(System.getenv("STANDALONE_SYSTEMSERVER_JARS"))) {
            throw new AssertionError("unexpected system server class paths");
        }
        // Invoke the two original ZygoteInit entry points called by native Android.
        Class<?> zygote = resolve("com.android.internal.os.ZygoteInit");
        Method parent = zygote.getDeclaredMethod("getOrCreateSystemServerClassLoader");
        parent.setAccessible(true);
        ClassLoader loader = (ClassLoader) parent.invoke(null);
        Method prefetch = zygote.getDeclaredMethod("prefetchStandaloneSystemServerJars");
        prefetch.setAccessible(true);
        prefetch.invoke(null);
        Method lookup = resolve("com.android.internal.os.SystemServerClassLoaderFactory")
                .getMethod("getOrCreateClassLoader", String.class, ClassLoader.class, boolean.class);
        java.util.Set<ClassLoader> children = new java.util.HashSet<>();
        boolean connectivity = false;
        for (String jar : standalone.split(":", -1)) {
            String service;
            switch (jar) {
                case "/apex/com.android.tethering/javalib/service-connectivity.jar":
                    service = "com.android.server.NetworkStatsServiceInitializer";
                    connectivity = true;
                    break;
                case "/apex/com.android.os.statsd/javalib/service-statsd.jar":
                    service = "com.android.server.stats.StatsCompanion$Lifecycle";
                    break;
                case "/apex/com.android.profiling/javalib/service-profiling.jar":
                    service = "android.os.profiling.ProfilingService$Lifecycle";
                    break;
                case "/apex/com.android.scheduling/javalib/service-scheduling.jar":
                    service = "com.android.server.scheduling.RebootReadinessManagerService$Lifecycle";
                    break;
                default:
                    throw new AssertionError("unexpected standalone jar " + jar);
            }
            ClassLoader child = (ClassLoader) lookup.invoke(null, jar, loader, false);
            if (child.getParent() != loader || !children.add(child)
                    || Class.forName(service, false, child).getClassLoader() != child) {
                throw new AssertionError("unexpected standalone class ownership " + jar);
            }
        }
        if (!connectivity) throw new AssertionError("missing connectivity loader");
        System.out.println("framework: standalone connectivity class loader verified");
        return checkServerClasses(loader);
    }

    private static ClassLoader checkServerClasses(ClassLoader loader) throws Exception {
        Class<?> manager = Class.forName("com.android.server.am.ActivityManagerService", false, loader);
        Class<?> tasks = Class.forName("com.android.server.wm.ActivityTaskManagerService", false, loader);
        Class<?> packages = Class.forName("com.android.server.pm.PackageManagerService", false, loader);
        if (manager.getClassLoader() != loader || tasks.getClassLoader() != loader
                || packages.getClassLoader() != loader
                || !resolve("android.app.IActivityManager").isAssignableFrom(manager)
                || !resolve("android.app.IActivityTaskManager").isAssignableFrom(tasks)) {
            throw new AssertionError("Android service class ownership or AIDL hierarchy diverged");
        }
        System.out.println("framework: upstream activity, task, and package service classes resolved");
        return loader;
    }

    private static Class<?> resolve(String name) throws ClassNotFoundException {
        Class<?> type = Class.forName(name, false, null);
        if (!type.getName().equals(name) || type.getClassLoader() != Object.class.getClassLoader()) {
            throw new AssertionError("not a boot class: " + name);
        }
        return type;
    }

    private static void checkAssets(String library, String apk) throws Exception {
        System.load(library);
        Class<?> apkAssets = resolve("android.content.res.ApkAssets");
        Method load = apkAssets.getMethod("loadFromPath", String.class);
        Method stringFromPool = apkAssets.getDeclaredMethod("getStringFromPool", int.class);
        stringFromPool.setAccessible(true);
        Object assets = load.invoke(null, apk);
        try {
            if (!"Aether Activity Probe".contentEquals((CharSequence) stringFromPool.invoke(assets, 0))
                    || !"activity-probe-v1".contentEquals((CharSequence) stringFromPool.invoke(assets, 1))) {
                throw new AssertionError("resource string pool differs");
            }
        } finally {
            apkAssets.getMethod("close").invoke(assets);
        }
        try {
            load.invoke(null, apk + ".missing");
            throw new AssertionError("missing APK was accepted");
        } catch (InvocationTargetException expected) {
            if (!(expected.getCause() instanceof IOException)) {
                throw expected;
            }
        }
        System.out.println("framework: APK resource strings decoded and missing APK rejected");
    }

    private static void checkApkClasses(String apk) throws ClassNotFoundException {
        ClassLoader boot = Object.class.getClassLoader();
        PathClassLoader loader = new PathClassLoader(apk, boot);
        String activityName = "dev.aether.activityprobe.ProbeActivity";
        try {
            Class.forName(activityName, false, boot);
            throw new AssertionError("APK classes leaked into the boot class path");
        } catch (ClassNotFoundException expected) {
            // The guest APK belongs to its own application loader.
        }
        Class<?> activity = Class.forName(activityName, false, loader);
        Class<?> application = Class.forName(
                "dev.aether.activityprobe.ProbeApplication", false, loader);
        if (activity.getClassLoader() != loader || application.getClassLoader() != loader
                || activity.getSuperclass() != resolve("android.app.Activity")
                || application.getSuperclass() != resolve("android.app.Application")) {
            throw new AssertionError("APK classes have the wrong loader or framework parent");
        }
        System.out.println("framework: APK classes resolved in their own application loader");
    }

    private static void checkManifest(XmlResourceParser parser) throws Exception {
        String android = "http://schemas.android.com/apk/res/android";
        boolean manifest = false;
        boolean application = false;
        boolean activity = false;
        for (int event = parser.next(); event != XmlResourceParser.END_DOCUMENT;
                event = parser.next()) {
            if (event != XmlResourceParser.START_TAG) {
                continue;
            }
            if (parser.getDepth() == 1 && "manifest".equals(parser.getName())) {
                manifest = "dev.aether.activityprobe".equals(parser.getAttributeValue(null, "package"));
            } else if (parser.getDepth() == 2 && "application".equals(parser.getName())) {
                application = ".ProbeApplication".equals(parser.getAttributeValue(android, "name"));
            } else if (parser.getDepth() == 3 && "activity".equals(parser.getName())) {
                activity = ".ProbeActivity".equals(parser.getAttributeValue(android, "name"))
                        && parser.getAttributeBooleanValue(android, "exported", false);
            }
        }
        if (!manifest || !application || !activity) {
            throw new AssertionError("compiled APK manifest diverged");
        }
        System.out.println("framework: XmlBlock resolved the manifest and exported activity");
    }

    private static void checkApplicationResources(
            String binderLibrary, String library, String apk, boolean manifestOnly) throws Exception {
        System.load(binderLibrary);
        System.load(library);
        Class<?> apkAssets = resolve("android.content.res.ApkAssets");
        Object loaded = apkAssets.getMethod("loadFromPath", String.class).invoke(null, apk);
        try {
            try (XmlResourceParser parser = (XmlResourceParser) apkAssets
                    .getMethod("openXml", String.class).invoke(loaded, "AndroidManifest.xml")) {
                checkManifest(parser);
            }
            if (manifestOnly) {
                return;
            }
            if (Build.VERSION.SDK_INT != 35 || Build.SUPPORTED_64_BIT_ABIS.length == 0
                    || !"arm64-v8a".equals(Build.SUPPORTED_64_BIT_ABIS[0])) {
                throw new AssertionError("the reference SDK or ABI property diverged");
            }
            Class<?> builderType = resolve("android.content.res.AssetManager$Builder");
            Object builder = builderType.getConstructor().newInstance();
            builderType.getMethod("addApkAssets", apkAssets).invoke(builder, loaded);
            try (AssetManager manager = (AssetManager) builderType.getMethod("build").invoke(builder)) {
                DisplayMetrics metrics = new DisplayMetrics();
                metrics.setToDefaults();
                Configuration config = new Configuration();
                config.setToDefaults();
                Resources resources = new Resources(manager, metrics, config);
                int id = resources.getIdentifier("oracle", "string", "dev.aether.activityprobe");
                if (id == 0 || !"activity-probe-v1".contentEquals(resources.getText(id))
                        || resources.getIdentifier("missing", "string", "dev.aether.activityprobe") != 0) {
                    throw new AssertionError("application resource lookup diverged");
                }
                if (!"android".equals(resources.getResourcePackageName(android.R.string.ok))) {
                    throw new AssertionError("system resource table was not loaded");
                }
            }
        } finally {
            apkAssets.getMethod("close").invoke(loaded);
        }
        System.out.println("framework: Resources resolved application and system tables");
    }

    private static void checkBinder(String library) {
        System.load(library);
        long before = SystemClock.uptimeMillis();
        Binder owner = new Binder();
        Parcel parcel = Parcel.obtain();
        try {
            parcel.writeInt(42);
            parcel.writeString("aether-parcel");
            parcel.writeStrongBinder(owner);
            parcel.setDataPosition(0);
            if (parcel.readInt() != 42 || !"aether-parcel".equals(parcel.readString())
                    || parcel.readStrongBinder() != owner || parcel.dataAvail() != 0) {
                throw new AssertionError("Binder parcel round-trip diverged");
            }
            long identity = Binder.clearCallingIdentity();
            Binder.restoreCallingIdentity(identity);
        } finally {
            parcel.recycle();
        }
        if (SystemClock.uptimeMillis() < before) {
            throw new AssertionError("Android uptime regressed");
        }
        System.out.println("framework: upstream Binder and Parcel preserved the object and identity");
    }

    private static void checkDispatch(String binderLibrary, String queueLibrary) {
        checkBinder(binderLibrary);
        System.load(queueLibrary);
        Looper.prepare();
        Looper looper = Looper.myLooper();
        Handler handler = new Handler(looper);
        Thread owner = Thread.currentThread();
        int[] callbacks = {0};
        long deadline = SystemClock.uptimeMillis() + 20;
        if (!handler.post(() -> {
            if (Thread.currentThread() != owner || callbacks[0] != 0) {
                throw new AssertionError("immediate callback has the wrong order or thread");
            }
            callbacks[0]++;
        }) || !handler.postAtTime(() -> {
            if (Thread.currentThread() != owner || callbacks[0] != 1
                    || SystemClock.uptimeMillis() < deadline) {
                throw new AssertionError("delayed callback has the wrong order, thread or time");
            }
            callbacks[0]++;
            looper.quit();
        }, deadline)) {
            throw new AssertionError("Looper refused a callback before quit");
        }
        Looper.loop();
        if (callbacks[0] != 2 || handler.post(() -> {})) {
            throw new AssertionError("Looper did not finish exactly once and reject new work");
        }
        System.out.println("framework: upstream Looper dispatched ordered callbacks and quit");
    }

    // The supervisor waits for the original RuleObserver to start before sending
    // each byte. Drive real file operations without invoking firewall callbacks.
    private static void exerciseRuleUpdates() {
        Thread writer = new Thread(() -> {
            String active = "/data/system/ifw/aether.xml";
            String parked = "/data/system/ifw/aether.tmp";
            try {
                if (System.in.read() != '1') throw new IOException("rule update command");
                android.system.Os.rename(active, parked);
                if (System.in.read() != '2') throw new IOException("rule restore command");
                android.system.Os.rename(parked, active);
                System.out.println("framework: restored private rule by rename");
            } catch (Exception error) {
                throw new AssertionError(error);
            }
        }, "aether-ifw-writer");
        writer.start();
    }

    public static void main(String[] args) throws Exception {
        Class<?> context = resolve("android.content.Context");
        Class<?> activity = resolve("android.app.Activity");
        Class<?> application = resolve("android.app.Application");
        if (!context.isAssignableFrom(activity) || !context.isAssignableFrom(application)) {
            throw new AssertionError("Android context hierarchy diverged");
        }
        resolve("android.app.ActivityThread");
        resolve("android.content.Intent");
        resolve("android.content.res.AssetManager");
        resolve("android.content.res.Resources");
        resolve("android.os.Looper");
        resolve("android.os.MessageQueue");
        System.out.println("framework: boot classes and context hierarchy resolved");
        boolean canonical = args.length > 0 && (args[0].equals("server-bootstrap-canonical")
                || args[0].equals("server-rule-updates-canonical"));
        if (args.length == 1 && args[0].equals("crypto")) {
            checkCrypto();
        } else if (args.length == 1 && args[0].equals("process-name")) {
            checkProcessName();
        } else if (args.length == 2 && args[0].equals("server-classes")) {
            checkServerClasses(args[1]);
        } else if ((canonical && (args.length == 3 || args.length == 4))
                || ((args.length == 5 || args.length == 6)
                && (args[0].equals("server-bootstrap") || args[0].equals("server-rule-updates")))) {
            if (canonical) {
                if (!canonicalRuntimeLoaded || !args[1].equals("/system/lib64/libaether_framework_binder.so")) {
                    throw new IllegalStateException("canonical launcher preflight missing");
                }
            } else {
                System.load(args[1]);
                System.load(args[2]);
                System.load(args[3]);
            }
            int classpath = canonical ? 2 : 4;
            ClassLoader loader = args.length == classpath + 2
                    ? prefetchServerClasses(args[classpath], args[classpath + 1], canonical)
                    : checkServerClasses(args[classpath]);
            Thread.currentThread().setContextClassLoader(loader);
            if (args[0].equals("server-rule-updates") || args[0].equals("server-rule-updates-canonical")) {
                exerciseRuleUpdates();
            }
            System.out.println("framework: entering upstream SystemServer.main");
            Class.forName("com.android.server.SystemServer", true, loader)
                    .getMethod("main", String[].class).invoke(null, (Object) new String[0]);
            throw new AssertionError("SystemServer.main returned");
        } else if (args.length == 2 && args[0].equals("queue")) {
            System.load(args[1]);
            Looper.prepare();
            Looper looper = Looper.myLooper();
            MessageQueue queue = Looper.myQueue();
            if (looper == null || queue == null || looper.getQueue() != queue
                    || looper.getThread() != Thread.currentThread()) {
                throw new AssertionError("Looper did not create an owned native queue");
            }
            looper.quit();
            System.out.println("framework: upstream MessageQueue initialized and woken on quit");
        } else if (args.length == 3 && args[0].equals("assets")) {
            checkAssets(args[1], args[2]);
            checkApkClasses(args[2]);
        } else if (args.length == 2 && args[0].equals("binder")) {
            checkBinder(args[1]);
        } else if (args.length == 3 && args[0].equals("dispatch")) {
            checkDispatch(args[1], args[2]);
        } else if (args.length == 4 && (args[0].equals("asset-manager") || args[0].equals("manifest"))) {
            checkApplicationResources(args[1], args[2], args[3], args[0].equals("manifest"));
        } else if (args.length == 8 && args[0].equals("r8-divergence")) {
            // Binder and Trace JNI, then the probe dex over both R8 module variants.
            System.load(args[1]);
            System.load(args[2]);
            ClassLoader loader = new PathClassLoader(args[3], Object.class.getClassLoader());
            try {
                Class.forName("dev.aether.r8probe.R8DivergenceProbe", true, loader)
                        .getMethod("main", String[].class)
                        .invoke(null, (Object) Arrays.copyOfRange(args, 3, 8));
            } catch (InvocationTargetException error) {
                throw new AssertionError("R8 divergence probe failed", error.getCause());
            }
        } else if (args.length == 4 && (args[0].equals("activity-thread") || args[0].equals("system-ui")
                || args[0].equals("probe-app") || args[0].equals("home-app"))) {
            System.load(args[1]);
            System.load(args[2]);
            String[] start = new String[0];
            if (args[0].equals("activity-thread")) {
                System.load(args[3]);
            } else if (args[0].equals("home-app")) {
                if (android.os.Process.myUid() != 10010 || !args[3].matches("seq=[1-9][0-9]*")) {
                    throw new SecurityException("unexpected Aether Home launch");
                }
                System.load("/system/lib64/libaether_classloader.so");
                start = new String[]{args[3]};
            } else if (args[0].equals("probe-app")) {
                if (android.os.Process.myUid() != 10009 || !args[3].matches("seq=[1-9][0-9]*")) {
                    throw new SecurityException("unexpected Activity Probe launch");
                }
                System.load("/system/lib64/libaether_classloader.so");
                // Android's public headless test API preserves View lifecycle and HWUI.
                android.graphics.HardwareRenderer.setDrawingEnabled(false);
                if (android.graphics.HardwareRenderer.isDrawingEnabled()) {
                    throw new IllegalStateException("headless drawing policy missing");
                }
                System.out.println("framework: headless HardwareRenderer output disabled");
                start = new String[]{args[3]};
            } else {
                if (android.os.Process.myUid() != 1000 || !args[3].matches("seq=[1-9][0-9]*")) {
                    throw new SecurityException("unexpected system application launch");
                }
                // Only the persistent platform package's android:ui worker.
                // Use the product policy before ActivityThread preloads HWUI.
                Class<?> renderer = resolve("android.view.ThreadedRenderer");
                renderer.getMethod("initForSystemProcess").invoke(null);
                if (renderer.getField("sRendererEnabled").getBoolean(null)) {
                    throw new IllegalStateException("headless system renderer policy missing");
                }
                System.out.println("framework: android:ui software drawing policy");
                start = new String[]{args[3]};
            }
            System.out.println("framework: entering upstream ActivityThread.main");
            resolve("android.app.ActivityThread").getMethod("main", String[].class)
                    .invoke(null, (Object) start);
            throw new AssertionError("ActivityThread.main returned");
        } else if (args.length != 0) {
            throw new IllegalArgumentException("unknown framework probe case");
        }
    }
}
