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

    private static boolean onIdle() {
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
            synchronized (read(tasks, "mGlobalLock")) {
                Object root = read(tasks, "mRootWindowContainer");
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

    private static void requestIdle(Object storage) {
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
            Looper main = Looper.getMainLooper();
            if (main == null || !new Handler(main).post(() ->
                    Looper.myQueue().addIdleHandler(HeadlessServer::onIdle))) {
                throw new IllegalStateException("no main queue");
            }
        } catch (Exception error) {
            error.printStackTrace(System.err);
        }
    }

    public static void main(String[] args) throws Exception {
        Thread request = new Thread(() -> {
            try {
                // One private command from the supervisor after the signed
                // launch request. It cannot grant storage or start an Activity.
                if (System.in.read() != 1) return;
                Object storage = Class.forName("android.os.ServiceManager")
                        .getMethod("getService", String.class).invoke(null, "mount");
                if (storage == null || !storage.getClass().getName().equals(
                        "com.android.server.StorageManagerService")
                        || !((Handler) read(storage, "mHandler")).post(() -> requestIdle(storage))) {
                    throw new IllegalStateException("no local storage handler");
                }
            } catch (Exception error) {
                error.printStackTrace(System.err);
            }
        }, "aether-idle-request");
        request.start();
        FrameworkProbe.main(args);
    }
}
