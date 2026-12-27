package dev.aether.webview;

import android.webkit.JavascriptInterface;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.HashMap;
import java.util.Map;
import java.util.TreeSet;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** The objects that an app lends to its page. Only annotated methods exist there. */
final class Bridge {
    private final Map<String, Object> objects = new HashMap<>();

    synchronized void put(String name, Object object) {
        objects.put(name, object);
    }

    synchronized void remove(String name) {
        objects.remove(name);
    }

    private static boolean offered(Method method) {
        return method.isAnnotationPresent(JavascriptInterface.class)
                && !Modifier.isStatic(method.getModifiers());
    }

    synchronized JSONObject names() {
        JSONObject all = new JSONObject();
        for (Map.Entry<String, Object> entry : objects.entrySet()) {
            TreeSet<String> methods = new TreeSet<>();
            for (Method method : entry.getValue().getClass().getMethods()) {
                if (offered(method)) methods.add(method.getName());
            }
            try {
                all.put(entry.getKey(), new JSONArray(methods));
            } catch (JSONException e) {
                throw new IllegalArgumentException(e);
            }
        }
        return all;
    }

    /** The answer has `value`, `error`, or neither when the method returns nothing. */
    JSONObject call(JSONObject question) {
        Object object;
        synchronized (this) {
            object = objects.get(question.optString("object"));
        }
        JSONArray given = question.optJSONArray("arguments");
        String name = question.optString("method");
        if (object == null || given == null) return Link.body("error", "Java object is gone");
        for (Method method : object.getClass().getMethods()) {
            if (!offered(method) || !method.getName().equals(name)
                    || method.getParameterCount() != given.length()) {
                continue;
            }
            Class<?>[] types = method.getParameterTypes();
            Object[] arguments = new Object[types.length];
            for (int i = 0; i < types.length; i++) arguments[i] = argument(types[i], given.opt(i));
            try {
                // The class of the object is often private to the app.
                method.setAccessible(true);
                Object value = method.invoke(object, arguments);
                if (method.getReturnType() == void.class) return Link.body();
                boolean plain = value instanceof String || value instanceof Number
                        || value instanceof Boolean;
                if (value instanceof Character) return Link.body("value", (int) (Character) value);
                if (value instanceof Number && !Double.isFinite(((Number) value).doubleValue())) plain = false;
                return Link.body("value", plain ? value : JSONObject.NULL);
            } catch (InvocationTargetException e) {
                android.util.Log.w(Factory.TAG, "the app failed in " + name, e.getCause());
                return Link.body("error", "Java exception was raised during method invocation");
            } catch (IllegalAccessException e) {
                return Link.body("error", "Method not found");
            }
        }
        return Link.body("error", "Method not found");
    }

    /** What the bridge of the reference does with values that do not fit. */
    private static Object argument(Class<?> type, Object value) {
        if (value == JSONObject.NULL) value = null;
        if (type == String.class) {
            if (value == null || value instanceof JSONObject || value instanceof JSONArray) return null;
            if (value instanceof Double && (Double) value == Math.rint((Double) value)
                    && Math.abs((Double) value) < 1e15) {
                return String.valueOf(((Double) value).longValue());
            }
            return value.toString();
        }
        if (type == boolean.class) return value instanceof Boolean && (Boolean) value;
        Number number = value instanceof Number ? (Number) value : 0;
        if (type == int.class) return number.intValue();
        if (type == long.class) return number.longValue();
        if (type == double.class) return number.doubleValue();
        if (type == float.class) return number.floatValue();
        if (type == short.class) return number.shortValue();
        if (type == byte.class) return number.byteValue();
        if (type == char.class) return (char) number.intValue();
        return null;
    }
}
