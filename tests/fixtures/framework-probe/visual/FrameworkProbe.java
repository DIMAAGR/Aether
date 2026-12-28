// Separate boot entry for the signed visual fixture. The offscreen EGL
// provider cannot create an Android window surface. Let ViewRootImpl draw
// into its real Surface via Canvas, without disabling drawing or changing
// the APK, the system process or any other worker.
public final class FrameworkProbe implements android.app.Application.ActivityLifecycleCallbacks,
        android.text.TextWatcher, android.view.ViewTreeObserver.OnDrawListener {
    // Opt-in diagnostic for the pinned Counter. Do not replace its listener.
    private int change;
    private long before, after;
    public void beforeTextChanged(CharSequence s, int start, int count, int next) {
        before = System.nanoTime();
    }
    public void onTextChanged(CharSequence s, int start, int old, int count) {}
    public void afterTextChanged(android.text.Editable s) {
        after = System.nanoTime();
        if (!s.toString().equals("Count: " + ++change)) throw new IllegalStateException("unexpected count");
    }
    public void onDraw() {
        if (after == 0) return;
        long draw = System.nanoTime();
        System.out.println("mutation id=" + change + " pid=" + android.os.Process.myPid()
                + " before_ns=" + before + " after_ns=" + after + " draw_ns=" + draw);
        after = 0;
    }

    // Arm the observer only after the supervisor has received a close request.
    // Resize only the window of the resumed Activity of this signed worker,
    // whatever it covers. WMS owns relayout, ViewRootImpl redraws and Android
    // retains the Activity state.
    private static void configure(boolean presented, int width, int height) {
        try {
            Class<?> type = Class.forName("android.app.ActivityThread");
            Object thread = type.getMethod("currentActivityThread").invoke(null);
            java.lang.reflect.Field records = type.getDeclaredField("mActivities");
            records.setAccessible(true);
            java.util.Map<?, ?> activities = (java.util.Map<?, ?>) records.get(thread);
            android.app.Activity activity = null;
            for (java.util.Map.Entry<?, ?> entry : activities.entrySet()) {
                // ActivityLifecycleItem.ON_RESUME. r1 resumes one at a time here.
                Object state = entry.getValue().getClass().getMethod("getLifecycleState")
                        .invoke(entry.getValue());
                if (!Integer.valueOf(3).equals(state)) continue;
                if (activity != null) throw new SecurityException("ambiguous window");
                activity = (android.app.Activity) type
                    .getMethod("getActivity", android.os.IBinder.class)
                    .invoke(thread, entry.getKey());
            }
            if (activity == null || activity.isFinishing() || activity.isDestroyed()) return;
            android.view.Window window = activity.getWindow();
            if (!window.getDecorView().isAttachedToWindow()) return;
            if (presented) {
                // A visible hosted window has no independent device sleep timer.
                // WMS limits this request to visibility and releases it on death.
                // The Mac retains its own display and sleep policy.
                if (Boolean.getBoolean("aether.counter.text")
                        && activity.getPackageName().equals("dev.aether.probes.counter")) {
                    android.view.ViewGroup root = activity.findViewById(android.R.id.content);
                    android.view.ViewGroup panel = (android.view.ViewGroup) root.getChildAt(0);
                    android.widget.TextView value = (android.widget.TextView) panel.getChildAt(0);
                    FrameworkProbe observer = new FrameworkProbe();
                    value.addTextChangedListener(observer);
                    value.getViewTreeObserver().addOnDrawListener(observer);
                }
                window.addFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                System.out.println("window: requested keep-screen-on for presented Activity");
                return;
            }
            android.view.WindowManager.LayoutParams params = window.getAttributes();
            params.gravity = android.view.Gravity.TOP | android.view.Gravity.LEFT;
            window.setLayout(width, height);
            System.out.println("visual: window layout " + width + "x" + height);
        } catch (ReflectiveOperationException failure) {
            throw new IllegalStateException(failure);
        }
    }

    private static void observeClose() {
        try {
            java.io.DataInputStream input = new java.io.DataInputStream(System.in);
            for (;;) {
                int opcode = input.read();
                if (opcode < 0) return;
                if (opcode == 1) break;
                if ((opcode != 7 && opcode != 8) || input.readInt() != android.os.Process.myPid())
                    throw new SecurityException("invalid resize owner");
                int width = input.readInt(), height = input.readInt();
                if (opcode == 7 ? width != 0 || height != 0
                        : width < 240 || height < 240
                            || width > 4096 || height > 4096)
                    throw new SecurityException("invalid window geometry");
                new android.os.Handler(android.os.Looper.getMainLooper())
                    .post(() -> configure(opcode == 7, width, height));
            }
            android.app.Application app = (android.app.Application) Class.forName("android.app.ActivityThread")
                    .getMethod("currentApplication").invoke(null);
            app.registerActivityLifecycleCallbacks(new FrameworkProbe());
            System.out.println("visual: observing " + app.getPackageName());
        } catch (Exception failure) {
            throw new IllegalStateException(failure);
        }
    }

    private android.app.Activity paused;
    private boolean stopped;
    public void onActivityCreated(android.app.Activity a, android.os.Bundle state) {}
    public void onActivityStarted(android.app.Activity a) {}
    public void onActivityResumed(android.app.Activity a) {}
    public void onActivitySaveInstanceState(android.app.Activity a, android.os.Bundle state) {}
    public void onActivityPaused(android.app.Activity a) {
        paused = a;
        stopped = false;
        System.out.println("visual: paused " + a.getPackageName());
    }
    public void onActivityStopped(android.app.Activity a) {
        if (a == paused) {
            stopped = true;
            System.out.println("visual: stopped " + a.getPackageName());
        }
    }
    public void onActivityDestroyed(android.app.Activity a) {
        if (a == paused && stopped && a.isFinishing()) {
            a.getApplication().unregisterActivityLifecycleCallbacks(this);
            System.out.println("visual: destroyed finishing " + a.getPackageName());
        }
    }

    // AET-170 step 6: RuntimeInit.applicationInit, before any app code. The
    // Core derives both values from the admitted row; the hidden-API policy
    // was set when the VM started, as nativePostForkChild does in r1.
    private static void specialize(int target, String disabled) throws ReflectiveOperationException {
        long[] changes = disabled.isEmpty() ? new long[0]
                : java.util.Arrays.stream(disabled.split(",")).mapToLong(Long::parseLong).toArray();
        Class<?> type = Class.forName("dalvik.system.VMRuntime");
        Object runtime = type.getMethod("getRuntime").invoke(null);
        type.getMethod("setTargetSdkVersion", int.class).invoke(runtime, target);
        type.getMethod("setDisabledCompatChanges", long[].class).invoke(runtime, (Object) changes);
        System.out.println("art: visual target=" + type.getMethod("getTargetSdkVersion").invoke(runtime)
                + " disabled=" + java.util.Arrays.toString(changes));
    }

    // The part of RuntimeInit.commonInit that decides the default time zone.
    // Without it TimeZone.getDefault() ends in GMT.
    private static void timeZone() throws ReflectiveOperationException {
        java.lang.reflect.Method get = Class.forName("android.os.SystemProperties")
                .getMethod("get", String.class);
        java.util.function.Supplier<String> zone = () -> {
            try {
                return (String) get.invoke(null, "persist.sys.timezone");
            } catch (ReflectiveOperationException failure) {
                throw new IllegalStateException(failure);
            }
        };
        Class.forName("dalvik.system.RuntimeHooks")
                .getMethod("setTimeZoneIdSupplier", java.util.function.Supplier.class)
                .invoke(null, zone);
    }

    // RuntimeInit.preForkInit: the types of files that Android knows, in place
    // of the few of libcore. MimeTypeMap and URLConnection answer from them.
    private static void fileTypes() throws ReflectiveOperationException {
        java.lang.reflect.Method create = Class.forName("android.content.type.DefaultMimeMapFactory")
                .getMethod("create");
        java.util.function.Supplier<Object> types = () -> {
            try {
                return create.invoke(null);
            } catch (ReflectiveOperationException failure) {
                throw new IllegalStateException(failure);
            }
        };
        Class.forName("libcore.content.type.MimeMap")
                .getMethod("setDefaultSupplier", java.util.function.Supplier.class)
                .invoke(null, types);
    }

    // The part of RuntimeInit.commonInit that decides what an uncaught exception
    // does. The original handler writes FATAL EXCEPTION to the log before any
    // handler of the app, which may replace the default one and keep quiet. The
    // default prints what the supervisor follows: it ends the session, as
    // KillApplicationHandler ends the process.
    private static void uncaught() throws ReflectiveOperationException {
        Class<?> type = Class.forName("com.android.internal.os.RuntimeInit$LoggingHandler");
        java.lang.reflect.Constructor<?> make = type.getDeclaredConstructor();
        make.setAccessible(true);
        Thread.class.getMethod("setUncaughtExceptionPreHandler",
                Thread.UncaughtExceptionHandler.class).invoke(null, make.newInstance());
        Thread.setDefaultUncaughtExceptionHandler((thread, failure) -> {
            System.err.print("Exception in thread \"" + thread.getName() + "\" ");
            failure.printStackTrace(System.err);
        });
    }

    // AET-226: SurfaceView clears the window under it with this operation of the
    // renderer, through the layers of the views above it. The WebView of Aether
    // is not of the boot class path, so ART hides the method from it. This is
    // the only one that it gets, and it only draws.
    private static java.lang.reflect.Method hole;

    public static void punchHole(android.graphics.Canvas canvas, float left, float top,
            float right, float bottom) throws ReflectiveOperationException {
        hole.invoke(canvas, left, top, right, bottom, 0f, 0f, 1f);
    }

    public static void main(String[] args) throws Throwable {
        if (args.length != 6 || !"hello-app".equals(args[0])
                || android.os.Process.myUid() != 10009 || !args[3].matches("seq=[1-9][0-9]*")
                || !args[4].matches("target-sdk=[1-9][0-9]*")
                || !args[5].matches("art-disabled=([1-9][0-9]*(,[1-9][0-9]*)*)?")) {
            throw new SecurityException("unexpected visual worker");
        }
        System.load(args[1]);
        System.load(args[2]);
        System.load("/system/lib64/libaether_classloader.so");
        if (!android.graphics.HardwareRenderer.isDrawingEnabled()) {
            throw new IllegalStateException("drawing disabled");
        }
        specialize(Integer.parseInt(args[4].substring("target-sdk=".length())),
                args[5].substring("art-disabled=".length()));
        fileTypes();
        timeZone();
        uncaught();
        Class<?> f = float.class;
        hole = android.graphics.Canvas.class.getMethod("punchHole", f, f, f, f, f, f, f);
        new Thread(FrameworkProbe::observeClose, "visual-close-observer").start();
        System.out.println("framework: entering ActivityThread with the original renderer");
        try {
            Class.forName("android.app.ActivityThread").getMethod("main", String[].class)
                    .invoke(null, (Object) new String[]{args[3]});
        } catch (java.lang.reflect.InvocationTargetException failure) {
            // As RuntimeInit.MethodAndArgsCaller, so that the app's failure is
            // what its handlers and the log name.
            throw failure.getCause();
        }
        throw new AssertionError("ActivityThread.main returned");
    }
}
