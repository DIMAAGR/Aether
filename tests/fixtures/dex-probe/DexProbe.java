public final class DexProbe {
    static int bias = 2;

    static int result() {
        int[] values = {4, 6, 10};
        int sum = 0;
        for (int value : values) {
            sum += value;
        }
        return sum * 2 + bias;
    }

    public static void main(String[] args) {
        if (args.length == 1 && args[0].equals("throw")) {
            throw new IllegalStateException("aether-dex-probe");
        }
        System.out.println("dex: " + result());
        try {
            Integer.parseInt("aether");
            throw new AssertionError("missing exception");
        } catch (NumberFormatException expected) {
            System.out.println("exception: NumberFormatException");
        }
    }
}
