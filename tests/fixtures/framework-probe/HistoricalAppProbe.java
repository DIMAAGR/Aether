import android.os.Process;
import java.util.Arrays;

/** Specialize the three pinned historical ActivityThread workers before entry. */
public final class HistoricalAppProbe {
    public static void main(String[] args) throws Exception {
        if (args.length != 6 || !args[3].matches("seq=[1-9][0-9]*")
                || !args[4].equals("target-sdk=35")
                || !args[5].equals("art-disabled=166236554")) {
            throw new SecurityException("unexpected historical worker specialization");
        }
        int expectedUid;
        switch (args[0]) {
            case "home-app": expectedUid = 10010; break;
            case "probe-app": expectedUid = 10009; break;
            case "system-ui": expectedUid = 1000; break;
            default: throw new SecurityException("unexpected historical worker profile");
        }
        if (Process.myUid() != expectedUid) {
            throw new SecurityException("unexpected historical worker UID");
        }
        int target = Integer.parseInt(args[4].substring("target-sdk=".length()));
        long[] disabled = {Long.parseLong(args[5].substring("art-disabled=".length()))};
        Class<?> type = Class.forName("dalvik.system.VMRuntime");
        Object runtime = type.getMethod("getRuntime").invoke(null);
        type.getMethod("setTargetSdkVersion", int.class).invoke(runtime, target);
        type.getMethod("setDisabledCompatChanges", long[].class).invoke(runtime, (Object) disabled);
        System.out.println("art: historical profile=" + args[0] + " target="
                + type.getMethod("getTargetSdkVersion").invoke(runtime)
                + " disabled=" + Arrays.toString(disabled));
        FrameworkProbe.main(Arrays.copyOf(args, 4));
    }
}
