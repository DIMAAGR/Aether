public final class PropertiesProbe {
    private static native int readProperties();
    private static native int observePublication();

    public static void main(String[] args) {
        System.load("/data/local/tmp/aether-diff/libaether_properties_probe.so");
        int status = readProperties();
        if (status != 0) {
            throw new AssertionError("Bionic property probe status " + status);
        }
        System.out.println("properties: sdk=35 callback=matched absent=not-found wait=timed-out");
        if (args.length > 0) {
            status = observePublication();
            if (status != 0) {
                throw new AssertionError("Bionic publication probe status " + status);
            }
            System.out.println("properties: publication=observed property-serial=changed global-serial=changed");
        }
    }
}
