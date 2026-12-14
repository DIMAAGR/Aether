import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

/** Read the reference policy through the framework without opening a stream. */
public final class AudioPolicyProbe {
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
            } finally {
                range.invoke(null, (Object) null);
            }
        } finally {
            route.invoke(null, (Object) null);
        }
    }
}
