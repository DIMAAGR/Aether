// Separate boot entry for the signed visual fixture. The offscreen EGL
// provider cannot create an Android window surface. Let ViewRootImpl draw
// into its real Surface via Canvas, without disabling drawing or changing
// the APK, the system process or any other worker.
public final class FrameworkProbe implements android.app.Application.ActivityLifecycleCallbacks {
    // Arm the observer only after the supervisor has received a close request.
    // No mutation of Application, Instrumentation or the Activity is necessary.
    private static void observeClose() {
        try {
            if (System.in.read() != 1) return;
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

    public static void main(String[] args) throws Exception {
        if (args.length != 4 || !"hello-app".equals(args[0])
                || android.os.Process.myUid() != 10009 || !args[3].matches("seq=[1-9][0-9]*")) {
            throw new SecurityException("unexpected visual worker");
        }
        System.load(args[1]);
        System.load(args[2]);
        System.load("/system/lib64/libaether_classloader.so");
        Class.forName("android.view.ThreadedRenderer").getField("sRendererEnabled")
                .setBoolean(null, false);
        if (!android.graphics.HardwareRenderer.isDrawingEnabled()) {
            throw new IllegalStateException("drawing disabled");
        }
        new Thread(FrameworkProbe::observeClose, "visual-close-observer").start();
        System.out.println("framework: entering ActivityThread with software Canvas");
        Class.forName("android.app.ActivityThread").getMethod("main", String[].class)
                .invoke(null, (Object) new String[]{args[3]});
        throw new AssertionError("ActivityThread.main returned");
    }
}
