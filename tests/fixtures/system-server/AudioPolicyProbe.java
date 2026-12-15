import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

/** Read the reference policy through the framework without opening a stream. */
public final class AudioPolicyProbe {
    // Replay the hosted profile's negative inputs through the original framework.
    // DEVICE_NONE never names an output. Do not touch a connected device.
    private static void noOutput(Class<?> system) throws Exception {
        int none = system.getField("DEVICE_NONE").getInt(null);
        if (none != 0) throw new AssertionError("unexpected DEVICE_NONE");
        Method stream = system.getMethod("setStreamVolumeIndexAS", int.class, int.class, int.class);
        Class<?> attributes = Class.forName("android.media.AudioAttributes");
        Method set = system.getMethod("setVolumeIndexForAttributes", attributes, int.class, int.class);
        Class<?> group = Class.forName("android.media.audiopolicy.AudioVolumeGroup");
        List<?> groups = (List<?>) group.getMethod("getAudioVolumeGroups").invoke(null);
        int[] indices = {3, 5, 5, 5, 6, 5, 7, 5, 11, 5, 6, 5, 5, 5, 5};
        Set<Integer> seen = new HashSet<>();
        System.out.println("negative pid=" + android.os.Process.myPid());
        for (Object item : groups) {
            int[] types = (int[]) group.getMethod("getLegacyStreamTypes").invoke(item);
            List<?> attrs = (List<?>) group.getMethod("getAudioAttributes").invoke(item);
            if (types.length != 1 || attrs.isEmpty() || !seen.add(types[0])) {
                throw new AssertionError("unexpected group " + item);
            }
            int type = types[0];
            int index = indices[type];
            int status = (int) set.invoke(null, attrs.get(0), index, none);
            System.out.println("no output code=21 stream=" + type + " index=" + index + " status=" + status);
            if (status != 1) throw new AssertionError("attribute accepted or server lost");
            if (type < 12) {
                status = (int) stream.invoke(null, type, index, none);
                System.out.println("no output code=19 stream=" + type + " index=" + index + " status=" + status);
                if (status != 1) throw new AssertionError("stream accepted or server lost");
            }
        }
        if (seen.size() != indices.length) throw new AssertionError("missing groups");
    }

    public static void main(String[] args) throws Exception {
        Class<?> process = Class.forName("android.os.Process");
        long total = (Long) process.getMethod("getTotalMemory").invoke(null);
        long free = (Long) process.getMethod("getFreeMemory").invoke(null);
        try (java.io.BufferedReader in = new java.io.BufferedReader(
                new java.io.FileReader("/proc/meminfo"))) {
            String first = in.readLine();
            if (first == null || !first.startsWith("MemTotal:")
                    || Long.parseLong(first.split("\\s+")[1]) * 1024 != total
                    || free < 0 || free > total) {
                throw new AssertionError("inconsistent memory snapshot");
            }
        }
        System.out.println("memory total=" + total + " free+cached=" + free);
        Class<?> system = Class.forName("android.media.AudioSystem");
        Class<?> routing = Class.forName("android.media.AudioSystem$RoutingUpdateCallback");
        Class<?> volume = Class.forName("android.media.AudioSystem$VolumeRangeInitRequestCallback");
        Method route = system.getMethod("setRoutingCallback", routing);
        Method range = system.getMethod("setVolumeRangeInitRequestCallback", volume);
        Object listener = Proxy.newProxyInstance(AudioPolicyProbe.class.getClassLoader(),
                new Class<?>[]{routing, volume}, (receiver, method, arguments) -> {
                    System.out.println("observed " + method.getName());
                    return null;
                });
        route.invoke(null, listener);
        try {
            range.invoke(null, listener);
            try {
                System.out.println("routing and volume callbacks registered");
                Class<?> strategy = Class.forName("android.media.audiopolicy.AudioProductStrategy");
                Method get = strategy.getMethod("getAudioProductStrategies");
                List<?> strategies = (List<?>) get.invoke(null);
                if (strategies.isEmpty() || get.invoke(null) != strategies) {
                    throw new AssertionError("expected cached reference strategies");
                }
                Set<Integer> ids = new HashSet<>();
                for (Object item : strategies) {
                    int id = (Integer) strategy.getMethod("getId").invoke(item);
                    if (!ids.add(id)) throw new AssertionError("duplicate strategy " + id);
                    System.out.println(id + " " + strategy.getMethod("getName").invoke(item));
                }
                System.out.println("cached strategies=" + ids.size());
                if (args.length == 1 && args[0].equals("no-output")) noOutput(system);
            } finally {
                range.invoke(null, (Object) null);
            }
        } finally {
            route.invoke(null, (Object) null);
        }
    }
}
