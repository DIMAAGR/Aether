public final class BinderProbe {
    private static native int checkServices();

    public static void main(String[] args) {
        System.load("/data/local/tmp/aether-diff/libaether_binder_probe.so");
        int result = checkServices();
        if (result != 0) {
            throw new AssertionError("Binder probe status " + result);
        }
        System.out.println("binder: activity=present ping=ok absent=not-found");
    }
}
