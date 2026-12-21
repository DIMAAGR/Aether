import android.os.Handler;
import android.os.Looper;
import java.lang.reflect.Field;
import java.lang.reflect.Method;

// Android 15 r1 differential only. The owner of the boot transition remains
// ActivityTaskSupervisor. No ActivityRecord, idle reply or display is fabricated.
public final class HeadlessServer extends android.content.BroadcastReceiver {
    // Registered on the system main queue before requesting idle. Only a
    // wakeup for the private shell. The receiver never grants CE or launches.
    private boolean consumed;
    // Set only on the result receiver of the ordered ACTION_SHUTDOWN.
    private java.util.concurrent.CountDownLatch shutdownDelivered;

    @Override
    public void onReceive(android.content.Context context, android.content.Intent intent) {
        if (shutdownDelivered != null) {
            shutdownDelivered.countDown();
            return;
        }
        if (consumed || !android.content.Intent.ACTION_USER_UNLOCKED.equals(intent.getAction())
                || intent.getIntExtra("android.intent.extra.user_handle", -1) != 0) return;
        consumed = true;
        context.unregisterReceiver(this);
        System.out.println("headless: observed USER_UNLOCKED for user 0");
    }

    private static void observeUnlock() throws Exception {
        Class<?> thread = Class.forName("android.app.ActivityThread");
        Object current = thread.getMethod("currentActivityThread").invoke(null);
        android.content.Context context = (android.content.Context)
                thread.getMethod("getSystemContext").invoke(current);
        context.registerReceiver(new HeadlessServer(),
                new android.content.IntentFilter(android.content.Intent.ACTION_USER_UNLOCKED),
                android.content.Context.RECEIVER_NOT_EXPORTED);
    }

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

    // The visual package and launcher come from the Core's catalog record
    // through the supervisor's private stdin. No application can choose them.
    private static volatile String visualPackage, visualComponent;

    private static String readName(java.io.DataInputStream in, String pattern) throws java.io.IOException {
        String name = in.readUTF();
        if (name.length() > 255 || !name.matches(pattern)) throw new SecurityException("invalid visual identity");
        return name;
    }

    private static int checkFirewall(Object tasks, String pkg) throws Exception {
        String component = pkg.equals(visualPackage) ? visualComponent : pkg + ".ProbeActivity";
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
            if (pkg.equals(visualPackage)) observeUnlock();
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
                case 5: pkg = visualPackage; break;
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

    private static final int DRAIN_PACKAGES = 0x50;

    // Only the host supervisor owns stdin. No application can nominate
    // another process, target UID or display. Never wait for InputDispatcher
    // while holding the ATMS global lock.
    // Return true only when withdrawal consumed the drain command itself.
    private static boolean visualInput() throws Exception {
        String pkg = visualPackage;
        java.io.DataInputStream stream = new java.io.DataInputStream(System.in);
        final boolean trace = Boolean.getBoolean("aether.counter.trace");
        int gesture = 0;
        long down = 0;
        long[] held = new long[128];
        Object target = null;
        int producer = 0;
        for (;;) {
            int action = stream.read();
            if (action < 0) return false;
            // A lost producer cannot send finish. P is a standalone supervisor
            // command at a packet boundary, never an input action or a finish.
            if (action == DRAIN_PACKAGES) {
                System.out.println("headless: visual input withdrawn before finish");
                return true;
            }
            int pid = stream.readInt();
            int x = stream.readInt();
            int y = stream.readInt();
            if (pid <= 0 || (producer != 0 && producer != pid) || x < 0 || y < 0 || x >= 1080 || y >= 2400) {
                throw new SecurityException("invalid visual session");
            }
            producer = pid;
            long received = trace ? System.nanoTime() : 0;
            Method lookup = Class.forName("android.os.ServiceManager").getMethod("getService", String.class);
            Object tasks = lookup.invoke(null, "activity_task");
            synchronized (read(tasks, "mGlobalLock")) {
                Object root = read(tasks, "mRootWindowContainer");
                Object activity = call(root, "getTopResumedActivity");
                if (activity == null || (target != null && activity != target)
                        || !pkg.equals(read(activity, "packageName"))
                        || (int)call(activity, "getUid") != 10009 || (int)call(activity, "getPid") != pid) {
                    throw new SecurityException("visual owner changed");
                }
                target = activity;
                if (action == 9) {
                    Method finish = activity.getClass().getDeclaredMethod("finishIfPossible", String.class, boolean.class);
                    finish.setAccessible(true);
                    int result = (int)finish.invoke(activity, "aether-host-close", true);
                    if (result == 0) throw new IllegalStateException("finish refused");
                    System.out.println("visual: finish accepted pid=" + pid);
                    return false;
                }
                Object display = call(root, "getDefaultDisplay");
                Object focused = read(display, "mCurrentFocus");
                if (focused == null || read(focused, "mActivityRecord") != activity
                        || (int)read(focused, "mOwnerUid") != 10009 || (int)call(display, "getDisplayId") != 0) {
                    throw new SecurityException("visual target has no focus");
                }
            }
            long authorized = trace ? System.nanoTime() : 0;
            long now = android.os.SystemClock.uptimeMillis();
            android.view.InputEvent event;
            if (action == 4 || action == 5) {
                if (x >= held.length || y > 2 || (y == 2 && x != 29 && x != 31 && x != 50 && x != 52) || (held[x] == 0) != (action == 4)) {
                    throw new SecurityException("invalid key sequence");
                }
                if (action == 4) held[x] = now;
                event = new android.view.KeyEvent(held[x], now, action - 4, x, 0,
                        y == 1 ? android.view.KeyEvent.META_SHIFT_ON : y == 2 ? android.view.KeyEvent.META_CTRL_ON : 0,
                        android.view.KeyCharacterMap.VIRTUAL_KEYBOARD, 0, 0,
                        android.view.InputDevice.SOURCE_KEYBOARD);
                if (action == 5) held[x] = 0;
            } else {
                if (action > 3 || ((down == 0) != (action == 0))) throw new SecurityException("invalid gesture");
                if (action == 0) down = now;
                android.view.MotionEvent touch = android.view.MotionEvent.obtain(down, now, action, x, y, 0);
                touch.setSource(android.view.InputDevice.SOURCE_TOUCHSCREEN);
                event = touch;
            }
            try {
                long created = trace ? System.nanoTime() : 0;
                Object input = lookup.invoke(null, "input");
                Method inject = Class.forName("android.hardware.input.IInputManager")
                        .getMethod("injectInputEventToTarget", android.view.InputEvent.class, int.class, int.class);
                long injecting = trace ? System.nanoTime() : 0;
                if (!(boolean) inject.invoke(input, event, 2, 10009)) throw new IllegalStateException("input rejected");
                if (trace && action <= 1) {
                    long finished = System.nanoTime();
                    if (action == 0) gesture++;
                    System.out.println("dispatch id=" + gesture + " action=" + action + " pid=" + pid
                            + " tid=" + android.os.Process.myTid() + " received_ns=" + received
                            + " authorized_ns=" + authorized + " created_ns=" + created
                            + " injecting_ns=" + injecting + " finished_ns=" + finished);
                }
                System.out.println("visual: input finished pid=" + pid + " action=" + action + (action < 4 ? " x=" + x + " y=" + y : ""));
            } finally {
                if (event instanceof android.view.MotionEvent) ((android.view.MotionEvent) event).recycle();
            }
            if (action == 1 || action == 3) down = 0;
        }
    }

    private static void awaitPackageWriter(Handler writer) throws Exception {
        if (writer.getLooper() == Looper.myLooper()) {
            throw new IllegalStateException("cannot drain the calling queue");
        }
        java.util.concurrent.FutureTask<Boolean> fence =
                new java.util.concurrent.FutureTask<>(() -> true);
        if (!writer.post(fence)) throw new IllegalStateException("package writer stopped");
        fence.get(8, java.util.concurrent.TimeUnit.SECONDS);
    }

    // The last observed seal may precede a delayed PMS write. Serialize with
    // the original handler and drain the settings branch of PMS.shutdown().
    // Never wait on the host while holding the package manager lock.
    private static void drainPackages() throws Exception {
        Object binder = Class.forName("android.os.ServiceManager")
                .getMethod("getService", String.class).invoke(null, "package");
        Class<?> type = Class.forName("com.android.server.pm.PackageManagerService", false, binder.getClass().getClassLoader());
        if (!binder.getClass().getName().equals(type.getName() + "$IPackageManagerImpl")) {
            throw new SecurityException("unexpected package manager");
        }
        Object pm = type.cast(read(binder, "this$0"));
        Handler handler = (Handler) read(pm, "mHandler");
        Handler background = (Handler) read(pm, "mBackgroundHandler");
        Object lock = read(pm, "mLock");
        // Inlined by the pinned services.jar (3ba7e604…), classes2.dex,
        // PackageManagerService.shutdown offsets 002b, 0035 and 003f.
        final int WRITE_SETTINGS = 13, WRITE_DIRTY_PACKAGE_RESTRICTIONS = 14, WRITE_PACKAGE_LIST = 19;
        Method write = type.getDeclaredMethod("writeSettings", boolean.class);
        write.setAccessible(true);
        java.util.concurrent.FutureTask<Boolean> task = new java.util.concurrent.FutureTask<>(() -> {
            synchronized (lock) {
                boolean pending = handler.hasMessages(WRITE_SETTINGS)
                        || background.hasMessages(WRITE_DIRTY_PACKAGE_RESTRICTIONS)
                        || handler.hasMessages(WRITE_PACKAGE_LIST);
                if (pending) write.invoke(pm, true);
                return pending;
            }
        });
        if (!handler.post(task)) throw new IllegalStateException("package handler stopped");
        boolean written = task.get();
        // A dequeued WRITE_DIRTY_PACKAGE_RESTRICTIONS no longer appears in
        // hasMessages(). PMS releases mLock before writing ResilientAtomicFile.
        // Join the actual writer outside mLock, even when no flush was requested.
        Handler settings = (Handler) read(read(pm, "mSettings"), "mHandler");
        awaitPackageWriter(background);
        if (settings.getLooper() != background.getLooper()) awaitPackageWriter(settings);
        System.out.println("headless: package writer returned");
        System.out.println("headless: package write requested=" + written);
        System.out.println("headless: package queue drained");
    }

    private static final int SHUTDOWN = 0x53;

    // Gate OUT of the session (AET-157). ShutdownThread.run's own steps, each
    // through the original method, in its order. Its ProgressDialog needs HWUI
    // and a display event receiver, absent here, and there are no radios or
    // vibrator, so those three steps are the only ones left out. The last step
    // writes sys.powerctl, which the supervisor observes. It never proves the
    // drain: the supervisor checks that separately before Free.
    // One shutdown step on its own thread. A step that outlives its deadline is
    // reported with its Java stack and those of the framework threads it may
    // wait on. ART suspends them by checkpoint, without a signal. The caller
    // then never writes sys.powerctl: the supervisor records the drain expired.
    private static boolean step(String name, long deadline, java.util.concurrent.Callable<?> body)
            throws Exception {
        Throwable[] failure = new Throwable[1];
        Thread worker = new Thread(() -> {
            try {
                body.call();
            } catch (Throwable error) {
                failure[0] = error;
            }
        }, "aether-shutdown-" + name);
        worker.start();
        worker.join(deadline);
        if (failure[0] != null) throw new IllegalStateException("shutdown step " + name, failure[0]);
        if (!worker.isAlive()) return true;
        System.out.println("headless: shutdown step " + name + " blocked");
        for (java.util.Map.Entry<Thread, StackTraceElement[]> entry : Thread.getAllStackTraces().entrySet()) {
            Thread thread = entry.getKey();
            String trace = java.util.Arrays.toString(entry.getValue());
            if (thread == worker || trace.contains("BatteryStats") || trace.contains("power.stats")
                    || thread.getName().toLowerCase(java.util.Locale.ROOT).contains("batterystats")) {
                System.err.println("aether-shutdown: " + thread.getName() + " " + thread.getState());
                for (StackTraceElement frame : entry.getValue()) System.err.println("aether-shutdown: \tat " + frame);
            }
        }
        return false;
    }

    // Only the owned JNI inventory run enables this read-only observation.
    private static void observeOwnDebugMemory() throws Exception {
        int pid = android.os.Process.myPid();
        Method mem = android.os.Debug.class.getMethod("getMemInfo", long[].class);
        long[] values = new long[26]; // Debug.MEMINFO_COUNT in Android 15 r1
        mem.invoke(null, (Object) values);
        if (values[0] <= 0) throw new AssertionError("Debug.MEMINFO_TOTAL missing");
        boolean shortRejected = false;
        try {
            mem.invoke(null, (Object) new long[25]);
        } catch (java.lang.reflect.InvocationTargetException error) {
            Throwable cause = error.getCause();
            shortRejected = cause instanceof RuntimeException
                    && "outLen < MEMINFO_COUNT".equals(cause.getMessage());
        }
        if (!shortRejected) throw new AssertionError("Debug.getMemInfo accepted short array");
        android.os.Debug.MemoryInfo info = new android.os.Debug.MemoryInfo();
        Method own = android.os.Debug.class.getMethod("getMemoryInfo", int.class, android.os.Debug.MemoryInfo.class);
        boolean read = (boolean) own.invoke(null, pid, info);
        System.out.println("headless: debug-memory pid=" + pid + " count=" + values.length
                + " total_kb=" + values[0] + " short_rejected=true own_ok=" + read
                + " pss_kb=" + info.getTotalPss() + " private_dirty_kb=" + info.getTotalPrivateDirty());
    }

    private static void requestShutdown() throws Exception {
        if (Boolean.getBoolean("aether.own.debug.memory")) observeOwnDebugMemory();
        System.out.println("headless: shutdown requested");
        Class<?> thread = Class.forName("android.app.ActivityThread");
        Object current = thread.getMethod("currentActivityThread").invoke(null);
        android.content.Context context = (android.content.Context)
                thread.getMethod("getSystemContext").invoke(current);
        // 1. ACTION_SHUTDOWN to registered receivers, foreground, at most 10 s.
        HeadlessServer result = new HeadlessServer();
        result.shutdownDelivered = new java.util.concurrent.CountDownLatch(1);
        android.content.Intent intent = new android.content.Intent(android.content.Intent.ACTION_SHUTDOWN);
        intent.addFlags(android.content.Intent.FLAG_RECEIVER_FOREGROUND
                | android.content.Intent.FLAG_RECEIVER_REGISTERED_ONLY);
        android.os.UserHandle all = (android.os.UserHandle) android.os.UserHandle.class.getField("ALL").get(null);
        context.sendOrderedBroadcastAsUser(intent, all, null, result, null, 0, null, null);
        if (!result.shutdownDelivered.await(10, java.util.concurrent.TimeUnit.SECONDS)) {
            System.out.println("headless: shutdown broadcast timed out");
        }
        // 2. ActivityManager: activities to sleep, AppOps, UsageStats, BatteryStats, ProcessStats.
        Object am = Class.forName("android.app.ActivityManager").getMethod("getService").invoke(null);
        if (!step("activity", 12_000, () -> am.getClass().getMethod("shutdown", int.class).invoke(am, 10_000))) return;
        // 3. The real PackageManagerService.shutdown, through its local interface.
        Object binder = Class.forName("android.os.ServiceManager")
                .getMethod("getService", String.class).invoke(null, "package");
        ClassLoader services = binder.getClass().getClassLoader();
        Class<?> internal = Class.forName("android.content.pm.PackageManagerInternal", false, services);
        Object pm = Class.forName("com.android.server.LocalServices", false, services)
                .getMethod("getService", Class.class).invoke(null, internal);
        if (!step("package", 8_000, () -> internal.getMethod("shutdown").invoke(pm))) return;
        System.out.println("headless: framework shutdown completed");
        // 4. lowLevelShutdown writes sys.powerctl for init, here the supervisor.
        Class.forName("com.android.server.power.PowerManagerService", false, services)
                .getMethod("lowLevelShutdown", String.class).invoke(null, "aether-session");
    }

    public static void main(String[] args) throws Exception {
        Thread listener = new Thread(() -> {
            try {
                // One private command from the supervisor for direct idle or
                // the storage barrier alone. It cannot grant storage or start an Activity.
                // 5 opens the admitted app, 9 also relays its input. Both
                // carry the package and launcher from the Core's catalog record.
                int command = System.in.read();
                int request = command == 9 ? 5 : command;
                if (request < 1 || request == 4 || request > 5) return;
                if (request == 5) {
                    java.io.DataInputStream identity = new java.io.DataInputStream(System.in);
                    visualPackage = readName(identity, "[a-z][a-z0-9_]*(\\.[a-z][a-z0-9_]*)+");
                    visualComponent = readName(identity,
                            "[A-Za-z_][A-Za-z0-9_]*(\\.[A-Za-z_][A-Za-z0-9_$]*)+");
                }
                Object storage = Class.forName("android.os.ServiceManager")
                        .getMethod("getService", String.class).invoke(null, "mount");
                if (storage == null || !storage.getClass().getName().equals(
                        "com.android.server.StorageManagerService")
                        || !((Handler) read(storage, "mHandler")).post(() -> storageReady(storage, request))) {
                    throw new IllegalStateException("no local storage handler");
                }
                boolean drainPending = command == 9 && visualInput();
                int next = drainPending ? DRAIN_PACKAGES : System.in.read();
                if (request >= 5 && next == DRAIN_PACKAGES) {
                    drainPackages();
                    next = System.in.read();
                }
                // Fault control on a disposable environment only. Request the
                // upstream handler reset after the real unlock and app cycle.
                if (request == 3 && next == 4) {
                    Object local = read(storage, "mStorageManagerInternal");
                    Method reset = local.getClass().getDeclaredMethod("resetUser", int.class);
                    reset.setAccessible(true);
                    reset.invoke(local, 0);
                    next = System.in.read();
                }
                // The supervisor's last command in every mode. It never
                // replaces the drain above until the matrix approves it.
                if (next == SHUTDOWN) requestShutdown();
            } catch (Exception error) {
                error.printStackTrace(System.err);
            }
        }, "aether-idle-request");
        listener.start();
        FrameworkProbe.main(args);
    }
}
