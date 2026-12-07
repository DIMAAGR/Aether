public final class PropertiesProbe {
    private static native int readProperties();

    public static void main(String[] args) {
        System.load("/data/local/tmp/aether-diff/libaether_properties_probe.so");
        int status = readProperties();
        if (status != 0) {
            throw new AssertionError("Bionic property probe status " + status);
        }
        System.out.println("properties: sdk=35 callback=matched absent=not-found wait=timed-out");
    }
}
