import android.os.Binder;
import android.os.Handler;
import android.os.Looper;
import android.os.MessageQueue;
import android.os.Parcel;
import android.os.SystemClock;
import dalvik.system.PathClassLoader;
import java.io.IOException;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

public final class FrameworkProbe {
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
        if (args.length == 2 && args[0].equals("queue")) {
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
        } else if (args.length != 0) {
            throw new IllegalArgumentException("unknown framework probe case");
        }
    }
}
