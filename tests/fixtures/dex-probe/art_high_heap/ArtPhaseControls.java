// Diagnostic controls for three interpreted workloads. The AET-097 DEX is separate.
public final class ArtPhaseControls {
    private static final int OPERATIONS = 100_000;
    private static final int WARMUPS = 2;
    private static final int ROUNDS = 7;
    private static final Object LOCK = new Object();
    private static final String[] DIGITS = {"0", "1", "2", "3", "4", "5", "6", "7", "8", "9"};

    private interface Work {
        int run();
    }

    private static int strings(boolean format) {
        int sum = 0;
        for (int i = 0; i < OPERATIONS; i++) {
            String text = format ? Integer.toString(i) : DIGITS[i % DIGITS.length];
            sum = 31 * sum + text.charAt(text.length() - 1);
        }
        return sum;
    }

    private static int allocation(boolean allocate) {
        byte[][] ring = new byte[128][];
        int sum = 0;
        for (int i = 0; i < OPERATIONS; i++) {
            int slot = i & 127;
            byte[] previous = ring[slot];
            if (previous != null) {
                sum += previous[255];
            }
            byte[] next = allocate || previous == null ? new byte[256] : previous;
            next[255] = (byte) (i * 31);
            ring[slot] = next;
        }
        return sum;
    }

    private static int synchronizedLoop() {
        int sum = 0;
        for (int i = 0; i < OPERATIONS; i++) {
            synchronized (LOCK) {
                sum = sum * 31 + i;
            }
        }
        return sum;
    }

    private static int plainLoop() {
        int sum = 0;
        for (int i = 0; i < OPERATIONS; i++) {
            sum = sum * 31 + i;
        }
        return sum;
    }

    private static void pair(String phase, Work original, Work control, boolean reverse) {
        for (int i = -WARMUPS; i < ROUNDS; i++) {
            boolean controlFirst = ((i & 1) != 0) ^ reverse;
            long start = System.nanoTime();
            int first = (controlFirst ? control : original).run();
            long mid = System.nanoTime();
            int second = (controlFirst ? original : control).run();
            long end = System.nanoTime();
            if (first != second) {
                throw new AssertionError(phase);
            }
            if (i >= 0) {
                long originalNs = controlFirst ? end - mid : mid - start;
                long controlNs = controlFirst ? mid - start : end - mid;
                System.out.println("control " + phase + " " + i + " " + OPERATIONS + " "
                        + first + " " + originalNs + " " + controlNs);
            }
        }
    }

    public static void main(String[] args) {
        boolean reverse = args.length == 1 && args[0].equals("reverse");
        pair("strings", () -> strings(true), () -> strings(false), reverse);
        pair("allocation", () -> allocation(true), () -> allocation(false), reverse);
        pair("synchronized", ArtPhaseControls::synchronizedLoop, ArtPhaseControls::plainLoop, reverse);
    }
}
