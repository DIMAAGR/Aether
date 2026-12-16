// Separate boot entry for the signed visual fixture. The offscreen EGL
// provider cannot create an Android window surface. Let ViewRootImpl draw
// into its real Surface via Canvas, without disabling drawing or changing
// the APK, the system process or any other worker.
public final class FrameworkProbe {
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
        System.out.println("framework: entering ActivityThread with software Canvas");
        Class.forName("android.app.ActivityThread").getMethod("main", String[].class)
                .invoke(null, (Object) new String[]{args[3]});
        throw new AssertionError("ActivityThread.main returned");
    }
}
