package dev.aether.webview;

import android.util.Log;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Answers an interface of the platform with the public methods of an object
 * that have the same name and parameters. The rest is either known to change
 * nothing here, or refused by name.
 */
final class Dispatch implements InvocationHandler {
    private final Object target;
    private final Set<String> nothing;
    private final boolean refuse;
    private final Map<Method, Object> found = new ConcurrentHashMap<>();
    private static final Object ABSENT = new Object();

    private Dispatch(Object target, Set<String> nothing, boolean refuse) {
        this.target = target;
        this.nothing = nothing;
        this.refuse = refuse;
    }

    /** `refuse` throws for a method that is neither answered nor in `nothing`. */
    static <T> T of(Class<T> type, Object target, Set<String> nothing, boolean refuse) {
        return type.cast(Proxy.newProxyInstance(Dispatch.class.getClassLoader(),
                new Class<?>[] {type}, new Dispatch(target, nothing, refuse)));
    }

    @Override
    public Object invoke(Object proxy, Method method, Object[] arguments) throws Throwable {
        Object own = found.computeIfAbsent(method, m -> {
            if (m.getDeclaringClass() == Object.class) return m;
            Method match = same(m);
            if (match != null) return match;
            if (!nothing.contains(m.getName())) {
                Log.w(Factory.TAG, "not supported: " + m.getName());
            }
            return ABSENT;
        });
        if (own != ABSENT) {
            try {
                return ((Method) own).invoke(target, arguments);
            } catch (InvocationTargetException e) {
                throw e.getCause();
            }
        }
        if (refuse && !nothing.contains(method.getName())) {
            throw new UnsupportedOperationException(
                    "the WebView of Aether does not support " + method.getName());
        }
        return zero(method.getReturnType());
    }

    /** A parameter of a hidden type is an {@code Object} in the target. */
    private Method same(Method asked) {
        Class<?>[] types = asked.getParameterTypes();
        next:
        for (Method own : target.getClass().getMethods()) {
            if (!own.getName().equals(asked.getName()) || own.getParameterCount() != types.length) continue;
            Class<?>[] taken = own.getParameterTypes();
            for (int i = 0; i < types.length; i++) {
                if (taken[i] != types[i] && taken[i] != Object.class) continue next;
            }
            return own;
        }
        return null;
    }

    private static Object zero(Class<?> type) {
        if (type == boolean.class) return false;
        if (type == int.class) return 0;
        if (type == float.class) return 0f;
        if (type == long.class) return 0L;
        return null;
    }
}
