public final class ResolutionProbe {
    public static void main(String[] args) throws ClassNotFoundException {
        if (args.length != 1) throw new IllegalArgumentException("case");
        if (args[0].equals("missing-class")) {
            Class.forName("aether.fixture.Absent");
            throw new AssertionError("unexpected class");
        }
        if (!args[0].equals("linkage")) throw new IllegalArgumentException(args[0]);
        System.out.println("resolution: present=" + LinkageTarget.present());
        try {
            LinkageTarget.absent();
            throw new AssertionError("unexpected method");
        } catch (NoSuchMethodError expected) {
            System.out.println("resolution: missing-method=" + expected.getClass().getName());
        }
        System.out.println("resolution: resumed=" + LinkageTarget.present());
    }
}
