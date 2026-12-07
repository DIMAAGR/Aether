import android.os.Looper;
import android.os.MessageQueue;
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
        } else if (args.length != 0) {
            throw new IllegalArgumentException("unknown framework probe case");
        }
    }
}
