public final class JniProbe {
    private static native int roundTrip(int value, Object token);
    private static native boolean release(Object token);
    private static native void absent();

    private static int callback(int value) {
        return value * 3 + 7;
    }

    public static void main(String[] args) {
        System.load("/data/local/tmp/aether-diff/libaether_jni_probe.so");
        Object token = new Object();
        int result = roundTrip(5, token);
        if (result != 22 || release(new Object()) || !release(token) || release(token)) {
            throw new AssertionError("JNI return or reference identity");
        }
        try {
            absent();
            throw new AssertionError("unexpected native method");
        } catch (UnsatisfiedLinkError expected) {
            System.out.println("jni: missing-method=" + expected.getClass().getName());
        }
        if (roundTrip(-3, token) != -2 || !release(token)) {
            throw new AssertionError("JNI recovery");
        }
        System.out.println("jni: callback=22,-2 local=ok global=ok");
    }
}
