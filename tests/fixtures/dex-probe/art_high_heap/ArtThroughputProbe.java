// Fixed work for the interpreted ART comparison. Only phase boundaries read the clock.
public final class ArtThroughputProbe {
    private static final long CLASS_START = System.nanoTime();
    private static final int WARMUP = 2;
    private static final int ROUNDS = 7;
    private static final int OPERATIONS = 100_000;
    private static final Object LOCK = new Object();

    private interface Operation {
        int apply(int value);
    }

    private static class Shift implements Operation {
        public int apply(int value) {
            return value ^ (value >>> 3);
        }
    }

    private static final class Rotate extends Shift {
        public int apply(int value) {
            return Integer.rotateLeft(value, 5);
        }
    }

    private static final Operation[] DISPATCH = {new Shift(), new Rotate()};
    private static final Shift[] VIRTUAL = {new Shift(), new Rotate()};

    private static final class Cell {
        int value;
    }

    private static void measure(String phase, Operation operation) {
        int expected = 0;
        for (int round = -WARMUP; round < ROUNDS; round++) {
            long start = System.nanoTime();
            int checksum = operation.apply(OPERATIONS);
            long elapsed = System.nanoTime() - start;
            if (round == -WARMUP) {
                expected = checksum;
            } else if (checksum != expected) {
                throw new AssertionError(phase);
            }
            if (round >= 0) {
                System.out.println("throughput " + phase + " " + round + " " + OPERATIONS
                        + " " + checksum + " " + elapsed);
            }
        }
    }

    private static int arithmetic(int count) {
        int sum = 1;
        for (int i = 0; i < count; i++) {
            sum = Integer.rotateLeft(sum * 31 + i, 5);
        }
        return sum;
    }

    private static int fields(int count) {
        Cell cell = new Cell();
        int[] array = new int[128];
        for (int i = 0; i < count; i++) {
            int slot = i & 127;
            cell.value = array[slot] * 31 + i;
            array[(slot + 1) & 127] = cell.value;
        }
        return cell.value;
    }

    private static int dispatch(int count) {
        int sum = 1;
        for (int i = 0; i < count; i++) {
            int slot = i & 1;
            sum = DISPATCH[slot].apply(VIRTUAL[slot ^ 1].apply(sum + i));
        }
        return sum;
    }

    private static int strings(int count) {
        int sum = 0;
        for (int i = 0; i < count; i++) {
            String text = Integer.toString(i);
            sum = 31 * sum + text.charAt(text.length() - 1);
        }
        return sum;
    }

    private static int allocation(int count) {
        byte[][] ring = new byte[128][];
        int sum = 0;
        for (int i = 0; i < count; i++) {
            int slot = i & 127;
            byte[] previous = ring[slot];
            if (previous != null) {
                sum += previous[255];
            }
            byte[] next = new byte[256];
            next[255] = (byte) (i * 31);
            ring[slot] = next;
        }
        return sum;
    }

    private static int synchronize(int count) {
        int sum = 0;
        for (int i = 0; i < count; i++) {
            synchronized (LOCK) {
                sum = sum * 31 + i;
            }
        }
        return sum;
    }

    public static void main(String[] args) {
        long main = System.nanoTime();
        System.out.println("throughput-main " + CLASS_START + " " + main);
        measure("arithmetic", ArtThroughputProbe::arithmetic);
        measure("fields", ArtThroughputProbe::fields);
        measure("dispatch", ArtThroughputProbe::dispatch);
        measure("strings", ArtThroughputProbe::strings);
        measure("allocation", ArtThroughputProbe::allocation);
        measure("synchronized", ArtThroughputProbe::synchronize);
        System.out.println("throughput-end " + System.nanoTime());
    }
}
