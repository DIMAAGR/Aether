package dev.aether.r8probe;

import android.os.Binder;
import android.os.IBinder;
import android.os.Parcel;
import android.util.ArrayMap;
import android.util.ArraySet;
import dalvik.system.PathClassLoader;
import java.io.File;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.LinkedList;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import java.util.TreeSet;
import java.util.Vector;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.function.Function;

/**
 * Runs the classes that the two R8 library contexts emitted for service-permission
 * and service-sdksandbox, each module variant in its own class loader over the same
 * framework. Arguments: probe dex, permission build, permission r1, sandbox build,
 * sandbox r1.
 */
public final class R8DivergenceProbe {
    private static final int FIRST = IBinder.FIRST_CALL_TRANSACTION;
    private static final int LAST = IBinder.LAST_CALL_TRANSACTION;
    private static final int INTERFACE = IBinder.INTERFACE_TRANSACTION;
    // Binder.TRANSACTION_TRACE_NAME_ID_LIMIT in the reference framework.
    private static final int TRACE_LIMIT = 1024;
    private static final String WRONG_TOKEN = "dev.aether.r8probe.WrongInterface";
    private static final Set<String> OVERRIDES = new TreeSet<>(Arrays.asList(
            "getDefaultTransactionName", "getMaxTransactionId", "getTransactionName"));
    // Module, AIDL interface, server in this dex, and the number of AIDL methods.
    private static final Object[][] STUBS = {
        {"permission", "com.android.permission.jarjar.com.android.internal.infra.IAndroidFuture",
            "dev.aether.r8probe.PermissionFuture", 1},
        {"sdksandbox", "android.app.sdksandbox.ISdkSandboxManager",
            "dev.aether.r8probe.SandboxStubs$Manager", 15},
        {"sdksandbox", "android.app.sdksandbox.ISdkToServiceCallback",
            "dev.aether.r8probe.SandboxStubs$ToService", 5},
        {"sdksandbox", "android.app.sdksandbox.IUnloadSdkCallback",
            "dev.aether.r8probe.SandboxStubs$UnloadSdk", 1},
        {"sdksandbox", "com.android.sdksandbox.IComputeSdkStorageCallback",
            "dev.aether.r8probe.SandboxStubs$ComputeStorage", 1},
        {"sdksandbox", "com.android.sdksandbox.ILoadSdkInSandboxCallback",
            "dev.aether.r8probe.SandboxStubs$LoadSdk", 2},
        {"sdksandbox", "com.android.sdksandbox.IRequestSurfacePackageFromSdkCallback",
            "dev.aether.r8probe.SandboxStubs$SurfacePackage", 2},
        {"sdksandbox", "com.android.sdksandbox.IUnloadSdkInSandboxCallback",
            "dev.aether.r8probe.SandboxStubs$UnloadSdkInSandbox", 1},
    };

    private static Method max;
    private static Method name;
    private static Method trace;
    private static Method execute;
    private static Method resolve;
    private static Constructor<?> resolver;

    private R8DivergenceProbe() {}

    /**
     * One loader per module, as in system_server: the module dex first, then this
     * dex for the servers. Sharing the defining loader with the Stub mirrors the
     * module's own implementations and needs no types outside the module.
     */
    private static final class Variant {
        final String label;
        final ClassLoader permission;
        final ClassLoader sandbox;

        Variant(String label, String probe, String permissionPath, String sandboxPath) {
            ClassLoader boot = Object.class.getClassLoader();
            this.label = label;
            permission = new PathClassLoader(permissionPath + File.pathSeparator + probe, boot);
            sandbox = new PathClassLoader(sandboxPath + File.pathSeparator + probe, boot);
        }

        ClassLoader module(String name) {
            return name.equals("permission") ? permission : sandbox;
        }
    }

    private static void check(boolean condition, String message) {
        if (!condition) {
            throw new AssertionError(message);
        }
    }

    private static Method hidden(Class<?> owner, String method, Class<?>... types)
            throws NoSuchMethodException {
        Method found = owner.getDeclaredMethod(method, types);
        found.setAccessible(true);
        return found;
    }

    private static Throwable unwrap(Throwable error) {
        return error instanceof InvocationTargetException ? error.getCause() : error;
    }

    private static String expectedTrace(String simple, int code, int highest, String method) {
        boolean userDefined = highest == 0;
        int length = (userDefined ? TRACE_LIMIT : Math.min(highest, TRACE_LIMIT)) + 1;
        int index = userDefined ? code : code - FIRST;
        if (index < 0 || index >= length) {
            return null;
        }
        return "AIDL::java::" + simple + (method != null ? "::" + method : "::#" + code)
                + "::server";
    }

    private static int[] codes(int methods) {
        int[] codes = new int[methods + 6];
        for (int code = 0; code <= methods + 1; code++) {
            codes[code] = code;
        }
        codes[methods + 2] = TRACE_LIMIT;
        codes[methods + 3] = TRACE_LIMIT + 1;
        codes[methods + 4] = LAST;
        codes[methods + 5] = INTERFACE;
        return codes;
    }

    private static String call(Binder binder, boolean native_, int code, String token,
            boolean nullArgument) {
        Parcel data = Parcel.obtain();
        Parcel reply = Parcel.obtain();
        try {
            if (token != null) {
                data.writeInterfaceToken(token);
            }
            if (nullArgument) {
                data.writeInt(0);
            }
            data.setDataPosition(0);
            boolean handled;
            try {
                handled = native_
                        ? (Boolean) execute.invoke(binder, code, data, reply, 0, -1)
                        : binder.transact(code, data, reply, 0);
            } catch (Exception error) {
                return "threw=" + unwrap(error).getClass().getName();
            }
            reply.setDataPosition(0);
            String body;
            if (reply.dataSize() == 0) {
                body = "empty";
            } else if (code == INTERFACE) {
                body = "descriptor=" + reply.readString();
            } else {
                try {
                    reply.readException();
                    body = "no-exception";
                } catch (RuntimeException error) {
                    body = "exception=" + error.getClass().getName();
                }
            }
            return "handled=" + handled + " reply=" + body;
        } finally {
            data.recycle();
            reply.recycle();
        }
    }

    /** Lines that must match between variants: dispatch through both entry paths. */
    private static void dispatch(Binder binder, String iface, String simple, List<String> lines)
            throws Exception {
        for (boolean native_ : new boolean[] {false, true}) {
            String path = native_ ? "execTransactInternal" : "transact";
            lines.add(simple + " " + path + " interface "
                    + call(binder, native_, INTERFACE, null, false));
            lines.add(simple + " " + path + " wrong-token "
                    + call(binder, native_, FIRST, WRONG_TOKEN, false));
            lines.add(simple + " " + path + " unknown-code "
                    + call(binder, native_, LAST, iface, false));
            if (iface.endsWith(".IAndroidFuture")) {
                Field completions = binder.getClass().getField("completions");
                Field last = binder.getClass().getField("lastFuture");
                int before = completions.getInt(binder);
                String result = call(binder, native_, FIRST, iface, true);
                lines.add(simple + " " + path + " complete " + result + " calls="
                        + (completions.getInt(binder) - before) + " argument="
                        + (last.get(binder) == null ? "null" : "set"));
            }
        }
    }

    /** Lines describing the transaction names; the variants differ here by design. */
    private static void names(Variant variant, Object[] stub, List<String> names,
            List<String> dispatch) throws Exception {
        String module = (String) stub[0];
        String iface = (String) stub[1];
        int methods = (Integer) stub[3];
        boolean r1 = variant.label.equals("r1");
        Class<?> stubClass = Class.forName(iface + "$Stub", false, variant.module(module));
        Class<?> serverClass = Class.forName((String) stub[2], true, variant.module(module));
        check(stubClass.getClassLoader() == variant.module(module)
                && serverClass.getClassLoader() == variant.module(module)
                && serverClass.getSuperclass() == stubClass, "server loader for " + iface);
        Binder binder = (Binder) serverClass.getConstructor().newInstance();
        check(iface.equals(binder.getInterfaceDescriptor()), "descriptor of " + iface);
        String simple = iface.substring(iface.lastIndexOf('.') + 1);
        Set<String> declared = new TreeSet<>();
        for (Method method : stubClass.getDeclaredMethods()) {
            if (OVERRIDES.contains(method.getName())) {
                declared.add(method.getName());
            }
        }
        check(declared.equals(r1 ? OVERRIDES : Collections.emptySet()), "overrides of " + iface);
        int highest = (Integer) max.invoke(binder);
        check(highest == (r1 ? methods - 1 : 0), "highest transaction of " + iface);
        Method defaults = r1 ? stubClass.getMethod("getDefaultTransactionName", int.class) : null;
        Object names_ = resolver.newInstance();
        names.add(simple + " overrides=" + declared + " max=" + highest);
        for (int code : codes(methods)) {
            String method = (String) name.invoke(binder, code);
            String fallback = r1 ? (String) defaults.invoke(null, code) : null;
            String traced = (String) trace.invoke(binder, code);
            String resolved = (String) resolve.invoke(names_, serverClass, code);
            boolean known = code >= FIRST && code < FIRST + methods;
            check(Objects.equals(method, fallback) && (fallback != null) == (r1 && known),
                    "transaction name " + code + " of " + iface);
            check(Objects.equals(traced, expectedTrace(simple, code, highest, method)),
                    "trace name " + code + " of " + iface);
            check(Objects.equals(resolved, r1 ? fallback : String.valueOf(code)),
                    "resolved name " + code + " of " + iface);
            names.add(simple + " code=" + code + " name=" + method + " trace=" + traced
                    + " resolver=" + resolved);
        }
        dispatch(binder, iface, simple, dispatch);
    }

    private enum Form { LIST, SET, OBJECT }

    private static String outcome(Object receiver, Object other, Form form) {
        int before = calls(receiver);
        String result;
        try {
            boolean equal;
            switch (form) {
                case LIST:
                    equal = RuntimeForms.viaList((List<?>) receiver, other);
                    break;
                case SET:
                    equal = RuntimeForms.viaSet((Set<?>) receiver, other);
                    break;
                default:
                    equal = RuntimeForms.viaObject(receiver, other);
            }
            result = String.valueOf(equal);
        } catch (RuntimeException error) {
            result = "threw=" + error.getClass().getName();
        }
        int count = calls(receiver) - before;
        return count == 0 ? result : result + " calls=" + count;
    }

    private static int calls(Object receiver) {
        if (receiver instanceof RuntimeForms.CountingList) {
            return ((RuntimeForms.CountingList) receiver).calls;
        } else if (receiver instanceof RuntimeForms.OddList) {
            return ((RuntimeForms.OddList) receiver).calls;
        } else if (receiver instanceof RuntimeForms.CountingSet) {
            return ((RuntimeForms.CountingSet) receiver).calls;
        } else if (receiver instanceof RuntimeForms.OddSet) {
            return ((RuntimeForms.OddSet) receiver).calls;
        }
        return 0;
    }

    private static Map<String, Function<List<String>, List<String>>> lists() {
        Map<String, Function<List<String>, List<String>>> lists = new LinkedHashMap<>();
        lists.put("ArrayList", ArrayList::new);
        lists.put("LinkedList", LinkedList::new);
        lists.put("Vector", Vector::new);
        lists.put("CopyOnWriteArrayList", CopyOnWriteArrayList::new);
        lists.put("Arrays.asList", items -> Arrays.asList(items.toArray(new String[0])));
        lists.put("List.of", items -> List.of(items.toArray(new String[0])));
        lists.put("unmodifiableList", items -> Collections.unmodifiableList(new ArrayList<>(items)));
        lists.put("synchronizedList", items -> Collections.synchronizedList(new ArrayList<>(items)));
        lists.put("subList", items -> {
            List<String> padded = new ArrayList<>(items);
            padded.add("tail");
            return padded.subList(0, items.size());
        });
        lists.put("CountingList", items -> new RuntimeForms.CountingList(new ArrayList<>(items)));
        return lists;
    }

    private static Map<String, Function<Set<String>, Set<String>>> sets() {
        Map<String, Function<Set<String>, Set<String>>> sets = new LinkedHashMap<>();
        sets.put("HashSet", HashSet::new);
        sets.put("LinkedHashSet", LinkedHashSet::new);
        sets.put("TreeSet", TreeSet::new);
        sets.put("ArraySet", ArraySet::new);
        sets.put("Set.of", items -> Set.of(items.toArray(new String[0])));
        sets.put("unmodifiableSet", items -> Collections.unmodifiableSet(new HashSet<>(items)));
        sets.put("synchronizedSet", items -> Collections.synchronizedSet(new HashSet<>(items)));
        sets.put("HashMap.keySet", items -> {
            Map<String, String> map = new HashMap<>();
            for (String item : items) {
                map.put(item, item);
            }
            return map.keySet();
        });
        sets.put("ArrayMap.keySet", items -> {
            ArrayMap<String, String> map = new ArrayMap<>();
            for (String item : items) {
                map.put(item, item);
            }
            return map.keySet();
        });
        sets.put("CountingSet", items -> new RuntimeForms.CountingSet(new HashSet<>(items)));
        return sets;
    }

    /** Own code: invoke-interface List/Set.equals against invoke-virtual Object.equals. */
    private static void forms(List<String> lines) {
        List<String> items = Arrays.asList("alpha", "beta");
        Map<String, Object> listArguments = new LinkedHashMap<>();
        listArguments.put("same", new ArrayList<>(items));
        listArguments.put("reordered", Arrays.asList("beta", "alpha"));
        listArguments.put("shorter", Collections.singletonList("alpha"));
        listArguments.put("set", new LinkedHashSet<>(items));
        listArguments.put("string", "alpha");
        listArguments.put("null", null);
        Map<String, Object> receivers = new LinkedHashMap<>();
        for (Map.Entry<String, Function<List<String>, List<String>>> entry : lists().entrySet()) {
            receivers.put("List " + entry.getKey(), entry.getValue().apply(items));
        }
        receivers.put("List emptyList", Collections.emptyList());
        receivers.put("List OddList", new RuntimeForms.OddList());
        Set<String> members = new HashSet<>(items);
        Map<String, Object> setArguments = new LinkedHashMap<>();
        setArguments.put("same", new HashSet<>(items));
        setArguments.put("subset", Collections.singleton("alpha"));
        setArguments.put("superset", new HashSet<>(Arrays.asList("alpha", "beta", "gamma")));
        setArguments.put("list", new ArrayList<>(items));
        setArguments.put("string", "alpha");
        setArguments.put("null", null);
        for (Map.Entry<String, Function<Set<String>, Set<String>>> entry : sets().entrySet()) {
            receivers.put("Set " + entry.getKey(), entry.getValue().apply(members));
        }
        receivers.put("Set emptySet", Collections.emptySet());
        receivers.put("Set OddSet", new RuntimeForms.OddSet());
        receivers.put("List null", null);
        receivers.put("Set null", null);
        for (Map.Entry<String, Object> receiver : receivers.entrySet()) {
            boolean set = receiver.getKey().startsWith("Set ");
            Map<String, Object> arguments = set ? setArguments : listArguments;
            for (Map.Entry<String, Object> argument : arguments.entrySet()) {
                Object other = argument.getValue();
                Object target = receiver.getValue();
                String byInterface = outcome(target, other, set ? Form.SET : Form.LIST);
                String byObject = outcome(target, other, Form.OBJECT);
                check(byInterface.equals(byObject), "equals forms diverged for "
                        + receiver.getKey() + " and " + argument.getKey());
                lines.add("forms " + receiver.getKey() + " " + argument.getKey() + "="
                        + byInterface);
            }
        }
    }

    private static Object broadcast(Constructor<?> constructor, String[] fields, String owner,
            int differing) throws Exception {
        Object broadcast = constructor.newInstance(owner);
        for (int index = 0; index < fields.length; index++) {
            Field field = broadcast.getClass().getDeclaredField(fields[index]);
            field.setAccessible(true);
            @SuppressWarnings("unchecked")
            List<String> list = (List<String>) field.get(broadcast);
            list.add("source-" + index);
            if (index == differing) {
                list.add("extra");
            }
        }
        return broadcast;
    }

    private static String equalsOutcome(Object receiver, Object other) {
        try {
            return String.valueOf(receiver.equals(other));
        } catch (RuntimeException error) {
            return "threw=" + error.getClass().getName();
        }
    }

    /** Module code whose List and Set equals calls changed form between the variants. */
    private static void moduleEquals(Variant variant, List<String> lines) throws Exception {
        Class<?> broadcastClass = Class.forName(
                "com.android.safetycenter.SafetyCenterConfigReader$Broadcast", true,
                variant.permission);
        Constructor<?> broadcastConstructor = broadcastClass.getDeclaredConstructor(String.class);
        broadcastConstructor.setAccessible(true);
        String[] fields = {
            "mSourceIdsForProfileParent", "mSourceIdsForProfileParentOnPageOpen",
            "mSourceIdsForManagedProfiles", "mSourceIdsForManagedProfilesOnPageOpen",
            "mSourceIdsForPrivateProfile", "mSourceIdsForPrivateProfileOnPageOpen",
        };
        Object base = broadcast(broadcastConstructor, fields, "owner", -1);
        lines.add("Broadcast same=" + base.equals(broadcast(broadcastConstructor, fields, "owner", -1)));
        for (int index = 0; index < fields.length; index++) {
            lines.add("Broadcast differs " + fields[index] + "="
                    + base.equals(broadcast(broadcastConstructor, fields, "owner", index)));
        }
        lines.add("Broadcast package="
                + base.equals(broadcast(broadcastConstructor, fields, "other", -1)));
        lines.add("Broadcast self=" + base.equals(base) + " null=" + base.equals(null)
                + " foreign=" + base.equals("owner"));

        Class<?> deduplication = Class.forName(
                "com.android.safetycenter.data.SafetyCenterIssueDeduplicator$DeduplicationInfo",
                true, variant.permission);
        Constructor<?> info = deduplication.getDeclaredConstructor(List.class, List.class, Map.class);
        info.setAccessible(true);
        List<String> kept = Arrays.asList("issue-a", "issue-b");
        List<String> filtered = Collections.singletonList("issue-c");
        Map<String, String> groups = Collections.singletonMap("issue-c", "group-1");
        for (Map.Entry<String, Function<List<String>, List<String>>> entry : lists().entrySet()) {
            List<String> first = entry.getValue().apply(kept);
            List<String> second = entry.getValue().apply(filtered);
            Object receiver = info.newInstance(first, second, groups);
            Object same = info.newInstance(new ArrayList<>(kept), new ArrayList<>(filtered),
                    new HashMap<>(groups));
            Object otherKept = info.newInstance(Collections.singletonList("issue-a"),
                    new ArrayList<>(filtered), groups);
            Object otherFiltered = info.newInstance(new ArrayList<>(kept),
                    Collections.emptyList(), groups);
            int before = calls(first) + calls(second);
            String results = "same=" + equalsOutcome(receiver, same)
                    + " kept=" + equalsOutcome(receiver, otherKept)
                    + " filtered=" + equalsOutcome(receiver, otherFiltered)
                    + " null=" + equalsOutcome(receiver, null);
            int count = calls(first) + calls(second) - before;
            lines.add("DeduplicationInfo " + entry.getKey() + " " + results
                    + (count == 0 ? "" : " calls=" + count));
        }

        Class<?> subDirectories = Class.forName(
                "com.android.server.sdksandbox.SdkSandboxStorageManager$SubDirectories", true,
                variant.sandbox);
        Constructor<?> directories = subDirectories.getDeclaredConstructor(String.class);
        directories.setAccessible(true);
        Method valid = subDirectories.getMethod("isValid", Set.class);
        Field sdk = subDirectories.getDeclaredField("mSdkSubDirs");
        Field internal = subDirectories.getDeclaredField("mInternalSubDirs");
        Field unknown = subDirectories.getDeclaredField("mHasUnknownSubDirs");
        Field required = subDirectories.getDeclaredField("INTERNAL_SUBDIRS");
        for (Field field : new Field[] {sdk, internal, unknown, required}) {
            field.setAccessible(true);
        }
        @SuppressWarnings("unchecked")
        Collection<String> requiredNames = (Collection<String>) required.get(null);
        Set<String> sdks = new HashSet<>(Arrays.asList("sdk.a", "sdk.b"));
        for (Map.Entry<String, Function<Set<String>, Set<String>>> entry : sets().entrySet()) {
            Object state = directories.newInstance("/aether-r8-probe/absent");
            @SuppressWarnings("unchecked")
            Map<String, String> sdkMap = (Map<String, String>) sdk.get(state);
            @SuppressWarnings("unchecked")
            Map<String, String> internalMap = (Map<String, String>) internal.get(state);
            check(sdkMap.isEmpty() && internalMap.isEmpty() && !unknown.getBoolean(state),
                    "absent sandbox directory produced entries");
            sdkMap.put("sdk.a", "sdk.a@1");
            sdkMap.put("sdk.b", "sdk.b@2");
            for (String name : requiredNames) {
                internalMap.put(name, name);
            }
            Function<Set<String>, Set<String>> make = entry.getValue();
            StringBuilder results = new StringBuilder("SubDirectories ").append(entry.getKey());
            results.append(" same=").append(valid.invoke(state, make.apply(sdks)));
            results.append(" missing=").append(
                    valid.invoke(state, make.apply(Collections.singleton("sdk.a"))));
            results.append(" extra=").append(valid.invoke(state,
                    make.apply(new HashSet<>(Arrays.asList("sdk.a", "sdk.b", "sdk.c")))));
            String removed = requiredNames.iterator().next();
            internalMap.remove(removed);
            results.append(" internal-missing=").append(valid.invoke(state, make.apply(sdks)));
            internalMap.put(removed, removed);
            unknown.setBoolean(state, true);
            results.append(" unknown=").append(valid.invoke(state, make.apply(sdks)));
            lines.add(results.toString());
        }
    }

    private static long aidlTag() throws Exception {
        return Class.forName("android.os.Trace").getField("TRACE_TAG_AIDL").getLong(null);
    }

    private static boolean traceEnabled() throws Exception {
        return (Boolean) Class.forName("android.os.Trace").getMethod("isTagEnabled", long.class)
                .invoke(null, aidlTag());
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 5) {
            throw new IllegalArgumentException("probe dex and four module paths expected");
        }
        max = hidden(Binder.class, "getMaxTransactionId");
        name = hidden(Binder.class, "getTransactionName", int.class);
        trace = hidden(Binder.class, "getTransactionTraceName", int.class);
        execute = hidden(Binder.class, "execTransactInternal", int.class, Parcel.class,
                Parcel.class, int.class, int.class);
        Class<?> resolverClass = Class.forName("com.android.internal.os.BinderTransactionNameResolver");
        resolver = resolverClass.getConstructor();
        resolve = resolverClass.getMethod("getMethodName", Class.class, int.class);

        boolean enabledBefore = traceEnabled();
        System.out.println("r8: trace tag AIDL=0x" + Long.toHexString(aidlTag()) + " enabled="
                + enabledBefore);

        Variant[] variants = {
            new Variant("build", args[0], args[1], args[3]),
            new Variant("r1", args[0], args[2], args[4]),
        };
        List<List<String>> dispatches = new ArrayList<>();
        List<List<String>> equalities = new ArrayList<>();
        for (Variant variant : variants) {
            List<String> names = new ArrayList<>();
            List<String> dispatch = new ArrayList<>();
            List<String> equality = new ArrayList<>();
            for (Object[] stub : STUBS) {
                names(variant, stub, names, dispatch);
            }
            moduleEquals(variant, equality);
            for (String line : names) {
                System.out.println("r8: " + variant.label + " names " + line);
            }
            for (String line : dispatch) {
                System.out.println("r8: " + variant.label + " dispatch " + line);
            }
            for (String line : equality) {
                System.out.println("r8: " + variant.label + " equals " + line);
            }
            dispatches.add(dispatch);
            equalities.add(equality);
        }
        check(traceEnabled() == enabledBefore, "the AIDL trace tag changed during the probe");
        check(dispatches.get(0).equals(dispatches.get(1)), "Binder dispatch diverged");
        check(equalities.get(0).equals(equalities.get(1)), "module equals diverged");
        List<String> forms = new ArrayList<>();
        forms(forms);
        for (String line : forms) {
            System.out.println("r8: " + line);
        }
        System.out.println("framework: R8 variants dispatched Binder transactions identically");
        System.out.println("framework: R8 variants differ in transaction names only as derived");
        System.out.println("framework: R8 variants and invocation forms resolved equals identically");
    }
}
