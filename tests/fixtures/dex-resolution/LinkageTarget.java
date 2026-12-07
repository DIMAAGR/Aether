// API used at compile time. The runtime fixture omits absent().
final class LinkageTarget {
    static int present() { return 42; }
    static void absent() { throw new AssertionError("compile-time class packaged"); }
}
