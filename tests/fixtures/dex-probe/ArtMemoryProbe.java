import java.io.BufferedReader;
import java.io.FileReader;

public final class ArtMemoryProbe {
    private static volatile byte[] payload;

    private static void snapshot(String phase) throws Exception {
        try (BufferedReader status = new BufferedReader(new FileReader("/proc/self/status"))) {
            for (String line; (line = status.readLine()) != null; ) {
                if (line.startsWith("VmSize:") || line.startsWith("VmRSS:") ||
                    line.startsWith("VmHWM:") || line.startsWith("RssAnon:") || line.startsWith("Threads:")) {
                    System.out.println(phase + "\t" + line);
                }
            }
        }
        try (BufferedReader smaps = new BufferedReader(new FileReader("/proc/self/smaps_rollup"))) {
            for (String line; (line = smaps.readLine()) != null; ) {
                if (line.startsWith("Pss:") || line.startsWith("Private_Dirty:")) {
                    System.out.println(phase + "\t" + line);
                }
            }
        }
        Runtime runtime = Runtime.getRuntime();
        System.out.println(phase + "\tJavaUsedBytes:\t" + (runtime.totalMemory() - runtime.freeMemory()));
    }

    private static void allocate() {
        byte[] bytes = new byte[64 * 1024 * 1024];
        for (int i = 0; i < bytes.length; i += 16 * 1024) {
            bytes[i] = 42;
        }
        if (bytes[bytes.length - 16 * 1024] != 42) {
            throw new AssertionError("last page");
        }
        payload = bytes;
    }

    public static void main(String[] args) throws Exception {
        snapshot("before");
        allocate();
        snapshot("live");
        payload = null;
        System.gc();
        Thread.sleep(400);
        snapshot("after-gc");
    }
}
