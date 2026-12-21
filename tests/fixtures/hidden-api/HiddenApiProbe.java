// Reads one core-libart member of each hidden-API list from the application
// domain. The caller chooses the ART options. Reflection reports a denied
// member as absent, as an app observes it on Android.
public final class HiddenApiProbe {
    private interface Access { Object run() throws ReflectiveOperationException; }

    public static void main(String[] args) throws ReflectiveOperationException {
        if (args.length != 0) throw new IllegalArgumentException("arguments");
        report("unsupported", () -> call("dalvik.system.VMRuntime", "getCurrentInstructionSet"));
        report("max-target-o", () -> call("dalvik.system.CloseGuard", "isEnabled"));
        report("max-target-q", () -> Class.forName("libcore.util.EmptyArray")
                .getDeclaredField("BYTE").get(null));
        report("blocked", () -> call("dalvik.system.VMRuntime", "getSdkVersion"));
    }

    private static Object call(String type, String method) throws ReflectiveOperationException {
        return Class.forName(type).getDeclaredMethod(method).invoke(null);
    }

    private static void report(String list, Access access) throws ReflectiveOperationException {
        String result;
        try {
            if (access.run() == null) throw new AssertionError(list);
            result = "allowed";
        } catch (NoSuchMethodException | NoSuchFieldException denied) {
            result = denied.getClass().getSimpleName();
        }
        System.out.println("hidden-api: " + list + "=" + result);
    }
}
