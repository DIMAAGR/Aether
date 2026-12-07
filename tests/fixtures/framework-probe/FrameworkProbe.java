import android.os.Looper;
import android.os.MessageQueue;

public final class FrameworkProbe {
    private static Class<?> resolve(String name) throws ClassNotFoundException {
        Class<?> type = Class.forName(name, false, null);
        if (!type.getName().equals(name) || type.getClassLoader() != Object.class.getClassLoader()) {
            throw new AssertionError("not a boot class: " + name);
        }
        return type;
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
        } else if (args.length != 0) {
            throw new IllegalArgumentException("expected no args or queue NATIVE_LIBRARY");
        }
    }
}
