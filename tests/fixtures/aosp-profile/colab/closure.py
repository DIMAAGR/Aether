#!/usr/bin/env python3
"""Static closure of the M05 packages over the Blueprint files of the r1 manifest.

The Colab plan reveals one missing provider per Soong analysis. This tool reads
every Android.bp of android-15.0.0_r1 instead and lists the projects the four
packages reach, with the module chain that reaches each one.

The closure over-approximates Soong: every select(), soong_config and
architecture branch is followed, except branches for hosts other than Linux
glibc. It models the Soong rules that keep the closure small: SDK clients use
NDK and APEX stubs, java_sdk_library clients compiled against an SDK use the
generated stubs, an AIDL client uses one backend, and a prebuilt replaces a
source module absent from the checkout. The Ninja closure check of the plan
remains the authority.

Under an APEX root, a stub does not end the closure. Soong r1 builds the APEX
NOTICE from the transitive license metadata of its contents, and the metadata
of an NDK stub points to the library that implements it. A platform stub that
an APEX variant links remains a stub, since its metadata covers only the stub
variant. The Colab plan of 9 December 2026 found the NDK chain from
com.android.extservices to the platform libandroid. Below such a stub the
closure follows only module dependencies, since Soong derives meta_lic from
them: host tools invoked by path, such as the bindgen of rust_bindgen, stay out.

Fetch the Blueprint files with the fetch command, then run the closure:

    closure.py fetch manifest.xml bp/
    closure.py closure bp/ manifest.xml --have present.txt --root PermissionController ...
"""
import argparse
import collections
import concurrent.futures
import json
import re
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET
from pathlib import Path


# ---------------------------------------------------------------- Blueprint parser

class Select:
    def __init__(self, branches):
        self.branches = branches


TOKEN = re.compile(r'''
    (?P<ws>\s+|//[^\n]*|/\*.*?\*/)
  | (?P<str>"(?:\\.|[^"\\])*"|`[^`]*`)
  | (?P<int>-?\d+)
  | (?P<ident>[A-Za-z_][A-Za-z0-9_.]*)
  | (?P<op>\+=|[{}\[\]():,=+@])
''', re.S | re.X)


def tokenize(text):
    pos = 0
    out = []
    while pos < len(text):
        m = TOKEN.match(text, pos)
        if not m:
            raise SyntaxError(f"bad character {text[pos]!r} at {pos}")
        pos = m.end()
        if m.lastgroup != "ws":
            out.append((m.lastgroup, m.group()))
    out.append(("eof", ""))
    return out


class Parser:
    def __init__(self, text, scope):
        self.toks = tokenize(text)
        self.i = 0
        self.scope = scope

    def peek(self):
        return self.toks[self.i]

    def next(self):
        t = self.toks[self.i]
        self.i += 1
        return t

    def expect(self, value):
        t = self.next()
        if t[1] != value:
            raise SyntaxError(f"expected {value!r}, got {t[1]!r}")

    def parse(self):
        modules = []
        while self.peek()[0] != "eof":
            kind, name = self.next()
            if kind != "ident":
                raise SyntaxError(f"unexpected {name!r}")
            op = self.peek()[1]
            if op in ("=", "+="):
                self.next()
                value = self.expr()
                self.scope[name] = add(self.scope.get(name), value) if op == "+=" else value
            elif op in ("{", "("):
                self.next()
                modules.append((name, self.props("}" if op == "{" else ")")))
            else:
                raise SyntaxError(f"unexpected {op!r} after {name}")
        return modules

    def props(self, close):
        props = {}
        while self.peek()[1] != close:
            kind, key = self.next()
            if kind not in ("ident", "str"):
                raise SyntaxError(f"bad property name {key!r}")
            if self.peek()[1] not in (":", "="):
                raise SyntaxError(f"expected ':' after {key}")
            self.next()
            props[key.strip('"')] = self.expr()
            if self.peek()[1] == ",":
                self.next()
        self.next()
        return props

    def expr(self):
        value = self.term()
        while self.peek()[1] == "+":
            self.next()
            value = add(value, self.term())
        return value

    def skip_to(self, stop):
        depth = 0
        while True:
            tok = self.next()[1]
            if tok == "(":
                depth += 1
            elif tok == ")":
                depth -= 1
            elif tok == stop and depth == 0:
                return

    def term(self):
        kind, tok = self.next()
        if kind == "str":
            if tok.startswith("`"):
                return tok[1:-1]
            if "\\" not in tok:
                return tok[1:-1]
            try:
                return json.loads(tok)
            except ValueError:
                return re.sub(r"\\(.)", r"\1", tok[1:-1])
        if kind == "int":
            return int(tok)
        if tok == "[":
            items = []
            while self.peek()[1] != "]":
                items.append(self.expr())
                if self.peek()[1] == ",":
                    self.next()
            self.next()
            return items
        if tok == "{":
            return self.props("}")
        if tok == "(":
            items = [self.expr()]
            while self.peek()[1] == ",":
                self.next()
                if self.peek()[1] == ")":
                    break
                items.append(self.expr())
            self.expect(")")
            return items[0] if len(items) == 1 else tuple(items)
        if kind == "ident":
            if tok in ("true", "false"):
                return tok == "true"
            if tok in ("unset", "default", "any"):
                return None
            if tok == "select":
                # select(condition, { pattern: value, ... }): keep every value.
                self.expect("(")
                self.skip_to(",")
                self.expect("{")
                branches = []
                while self.peek()[1] != "}":
                    self.skip_to(":")
                    branches.append(self.expr())
                    if self.peek()[1] == ",":
                        self.next()
                self.next()
                if self.peek()[1] == ",":
                    self.next()
                self.expect(")")
                return Select(branches)
            if self.peek()[1] == "(":
                self.next()
                self.skip_to(")")
                return None
            return self.scope.get(tok)
        raise SyntaxError(f"unexpected {tok!r}")


def add(a, b):
    if a is None:
        return b
    if b is None:
        return a
    if isinstance(a, list) and isinstance(b, list):
        return a + b
    if isinstance(a, str) and isinstance(b, str):
        return a + b
    if isinstance(a, dict) and isinstance(b, dict):
        out = dict(a)
        for k, v in b.items():
            out[k] = add(out.get(k), v)
        return out
    return Select([a, b])


def flatten(v):
    if isinstance(v, str):
        return [v]
    if isinstance(v, Select):
        return [x for b in v.branches for x in flatten(b)]
    if isinstance(v, (list, tuple)):
        return [x for b in v for x in flatten(b)]
    return []


def load(root):
    """Parse Android.bp files with inherited variables and their build = [...] includes."""
    root = Path(root)
    modules = collections.defaultdict(list)
    errors = []
    scopes = {}
    for path in sorted(root.rglob("Android.bp"), key=lambda p: (len(p.parts), str(p))):
        parent = path.relative_to(root).parent
        d, scope = parent, {}
        while True:
            if d in scopes:
                scope = dict(scopes[d])
                break
            if d == Path("."):
                break
            d = d.parent
        queue, seen = [path], set()
        while queue:
            f = queue.pop()
            if f in seen or not f.is_file():
                continue
            seen.add(f)
            try:
                found = Parser(f.read_text(errors="replace"), scope).parse()
            except (SyntaxError, RecursionError, ValueError) as err:
                errors.append(f"{f.relative_to(root)}: {err}")
                continue
            for mtype, props in found:
                if isinstance(props.get("name"), str):
                    modules[props["name"]].append(
                        {"type": mtype, "props": props, "dir": str(f.parent.relative_to(root))})
            queue.extend(f.parent / inc for inc in flatten(scope.pop("build", None)))
        scopes[parent] = scope
    combined_apis(modules)
    return modules, errors


# Modules of frameworks/base/api/api.go r1 that combined_apis creates in a load hook.
CORE_LIBRARIES = {"art.module.public.api", "conscrypt.module.public.api", "i18n.module.public.api"}
NON_UPDATABLE = ["framework-virtualization", "framework-location"]


def combined_apis(modules):
    """Add the java libraries a combined_apis module creates, so the closure sees them.

    Their dependencies are only the module SDK stubs and implementations named by
    its bootclasspath; soong_config branches of its defaults are followed, as the
    closure does elsewhere.
    """
    for name, defs in list(modules.items()):
        for m in defs:
            if m["type"] != "combined_apis":
                continue
            bcp = flatten(m["props"].get("bootclasspath"))
            for d in flatten(m["props"].get("defaults")):
                for dm in modules.get(d, []):
                    for branch in (dm["props"].get("soong_config_variables") or {}).values():
                        if isinstance(branch, dict):
                            bcp += flatten(branch.get("bootclasspath"))
            bcp = sorted({b for b in bcp if isinstance(b, str)})
            updatable = [b for b in bcp if b not in CORE_LIBRARIES and b not in NON_UPDATABLE]
            stubs = {
                "all-modules-public-stubs": [b + ".stubs" for b in bcp],
                "all-updatable-modules-system-stubs": [b + ".stubs.system" for b in bcp if b not in NON_UPDATABLE],
                "all-modules-system-stubs": [b + ".stubs.system" for b in NON_UPDATABLE]
                + ["all-updatable-modules-system-stubs"],
                "framework-updatable-stubs-module_libs_api": [b + ".stubs.module_lib" for b in updatable],
                "updatable-framework-module-impl": [b + ".impl" for b in updatable],
                "all-framework-module-impl": [b + ".impl" for b in NON_UPDATABLE] + ["updatable-framework-module-impl"],
            }
            for lib, static in stubs.items():
                if lib not in modules:
                    modules[lib].append({"type": "java_library", "dir": m["dir"], "synthetic": name,
                                         "props": {"name": lib, "static_libs": static,
                                                   "sdk_version": "core_platform" if lib == "all-framework-module-impl"
                                                   else "module_current"}})


# ---------------------------------------------------------------- Dependency rules

LIST_DEPS = {
    "static_libs", "libs", "shared_libs", "header_libs", "whole_static_libs", "runtime_libs",
    "jni_libs", "plugins", "exported_plugins", "kotlin_plugins", "tools", "host_tools",
    "rustlibs", "rlibs", "dylibs", "proc_macros", "generated_headers", "generated_sources",
    "export_generated_headers", "imports", "uses_libs", "optional_uses_libs", "objs",
    "stub_only_libs", "api_libs", "implementation_libs", "java_libs", "interfaces",
    "system_modules", "aconfig_declarations", "api_srcs",
    # apex, bootclasspath_fragment, systemserverclasspath_fragment and apex_key
    "apps", "bootclasspath_fragments", "systemserverclasspath_fragments", "prebuilts",
    "compat_configs", "native_shared_libs", "binaries", "contents", "standalone_contents",
    "key", "stub_libs", "module",
}
PATH_DEPS = {"include_dirs", "system_include_dirs"}
SKIP_PROPS = {
    "data", "data_bins", "data_libs", "data_native_bins", "data_device_bins_both",
    "data_device_bins_first", "device_common_data", "host_common_data", "test_data",
    "test_suites", "required", "host_required", "target_required", "visibility",
    "default_visibility", "licenses", "default_applicable_licenses", "dist", "dists",
    "apex_available", "exclude_srcs", "exclude_static_libs", "exclude_shared_libs",
    "exclude_header_libs", "exclude_runtime_libs", "exclude_java_resources",
    "exclude_java_resource_dirs", "test_config", "test_config_template", "lint", "errorprone",
    "overrides", "vintf_fragments", "init_rc", "test_options", "per_testcase_directory",
    "instrumentation_for", "test_mainline_modules",
}
SKIP_BRANCHES = {
    "windows", "windows_x86", "windows_x86_64", "darwin", "darwin_x86_64", "darwin_arm64",
    "linux_musl", "musl", "linux_musl_x86", "linux_musl_x86_64", "linux_musl_arm64",
    "linux_bionic", "linux_bionic_arm64", "linux_bionic_x86_64", "riscv64", "android_riscv64",
    "x86", "android_x86", "android_x86_64", "linux_glibc_x86", "host_cross",
}
TEST_TYPES = re.compile(r"(_test|_test_host|_benchmark|_fuzz|_test_helper_app|_test_library|"
                        r"_robolectric_test|_test_import)$")
JAVA_TYPES = re.compile(r"^(java_library|java_library_static|java_library_host|android_library|android_app|"
                        r"java_sdk_library|java_binary|java_binary_host|java_aconfig_library|java_genrule|"
                        r"java_genrule_host|java_plugin|java_system_modules|runtime_resource_overlay|"
                        r"java_defaults|droidstubs|droiddoc|java_api_library|override_android_app)$")
CC_TYPES = re.compile(r"^(cc_|toolchain_library|ndk_|llndk_|vndk_)")
VENDOR_ONLY = re.compile(r"^(vndk_prebuilt_shared|vendor_snapshot.*|recovery_snapshot.*|llndk_.*|"
                         r"vendor_public_library|ramdisk_snapshot.*)$")
PREBUILT = re.compile(r"(_import|^prebuilt_|_prebuilt|^cc_prebuilt)")
CC_LINK = {"shared_libs", "runtime_libs"}
SUFFIXES = [
    re.compile(r"^(?P<b>.+?)(-V\d+)?-(java|ndk|cpp|rust|ndk_platform|java-source|java-shallow|"
               r"interface|api|java-source-gen|ndk-source|cpp-source|rust-source)$"),
    re.compile(r"^(?P<b>.+?)\.(stubs|impl|xml|stubs\.source|stubs\.system|stubs\.module_lib|"
               r"stubs\.test|stubs\.exportable)(\..+)?$"),
    re.compile(r"^(?P<b>.+?)-V\d+\.\d+-java(-shallow|-static|-constants)?$"),
    re.compile(r"^(?P<b>.+?)-V\d+$"),
    re.compile(r"^lib(?P<b>.+)$"),
    re.compile(r"^(?P<b>.+?)-public$"),
    re.compile(r"^prebuilt_(?P<b>.+)$"),
]


def walk(value, key, out):
    """Collect (kind, reference, property) triples from a property value."""
    if isinstance(value, (Select, tuple, list)):
        for v in (value.branches if isinstance(value, Select) else value):
            walk(v, key, out)
    elif isinstance(value, dict):
        for k, v in value.items():
            if k not in SKIP_PROPS and k not in SKIP_BRANCHES:
                walk(v, k, out)
    elif isinstance(value, str):
        if value.startswith(":") or (value.startswith("//") and ":" in value) or key in LIST_DEPS:
            out.append(("module", value, key))
        elif key in PATH_DEPS:
            out.append(("path", value, key))


def ref_name(ref):
    ref = ref.split("{", 1)[0]
    if ref.startswith("//"):
        ref = ref.split(":", 1)[1] if ":" in ref else ""
    return ref.lstrip(":")


def resolve(name, modules):
    if name in modules:
        return name
    hv = re.match(r"^(.+)-V(\d+\.\d+)-java", name)
    if hv and f"{hv.group(1)}@{hv.group(2)}" in modules:
        return f"{hv.group(1)}@{hv.group(2)}"
    for pat in SUFFIXES:
        m = pat.match(name)
        if m and m.group("b") in modules:
            return m.group("b")
    hv = re.match(r"^(.+@\d+\.\d+)(-.+)?$", name)
    if hv and hv.group(1) in modules:
        return hv.group(1)
    return None


def implicit(t, p, hidl_roots, mode, metadata=False):
    """Dependencies Soong adds without naming them in the Blueprint file.

    With metadata, the module is reached only for its license metadata: Soong
    derives meta_lic from module dependencies, so host tools invoked by path
    are left out.
    """
    deps = []
    device = not t.endswith("_host")
    exts = {Path(s).suffix for s in flatten(p.get("srcs"))}
    sdk = p.get("sdk_version")
    if isinstance(sdk, Select):
        sdk = next((b for b in sdk.branches if isinstance(b, str)), None)
    if JAVA_TYPES.match(t) and device:
        if sdk in (None, "") or p.get("platform_apis") is True:
            deps += ["framework", "ext", "legacy.core.platform.api.stubs", "core-lambda-stubs",
                     "legacy-core-platform-api-stubs-system-modules"]
            if t in ("android_app", "android_library"):
                deps.append("framework-res")
        elif sdk == "core_platform":
            deps += ["legacy.core.platform.api.stubs", "core-lambda-stubs",
                     "legacy-core-platform-api-stubs-system-modules"]
    # Host tools Soong invokes by path (HostToolPath, HostBinToolVariable): no module
    # dependency names them, and an absent provider leaves a Ninja input without a rule.
    if JAVA_TYPES.match(t) and device and not metadata:
        deps += ["soong_zip", "merge_zips", "zip2zip", "soong_javac_wrapper", "d8"]
        if t in ("android_app", "android_library", "android_test", "android_test_helper_app"):
            deps += ["aapt2", "manifest-merger", "manifest_fixer", "manifest_check", "zipalign", "apksigner", "r8"]
    if p.get("jarjar_rules"):
        deps.append("jarjar")
    if ".kt" in exts:
        deps += ["kotlin-stdlib", "kotlin-annotations"]
    if ".proto" in exts or "proto" in p:
        proto = p.get("proto") if isinstance(p.get("proto"), dict) else {}
        kind = proto.get("type") or "lite"
        deps.append("aprotoc")
        if JAVA_TYPES.match(t):
            deps.append({"nano": "libprotobuf-java-nano", "micro": "libprotobuf-java-micro",
                         "full": "libprotobuf-java-full", "stream": "protoc-gen-javastream"}
                        .get(kind, "libprotobuf-java-lite"))
        else:
            deps.append("libprotobuf-cpp-full" if kind == "full" else "libprotobuf-cpp-lite")
        deps += [("path", d) for d in flatten(proto.get("include_dirs"))]
    if ".aidl" in exts:
        deps.append("aidl")
    if t == "java_aconfig_library":
        deps += ["aconfig", "aconfig-annotations-lib", "unsupportedappusage"]
    if t in ("aconfig_declarations", "cc_aconfig_library"):
        deps.append("aconfig")
    if t == "cc_aconfig_library":
        # DepsMutator in r1 aconfig/codegen/cc_aconfig_library.go
        deps += ["libaconfig_storage_read_api_cc", "libbase", "liblog"]
        if p.get("mode") != "force-read-only":
            deps.append("server_configurable_flags")
    if t == "rust_bindgen" and not p.get("custom_bindgen") and not metadata:
        deps.append("bindgen")  # HostBinToolVariable in r1 rust/bindgen.go
    if t == "hidl_interface":
        deps += ["hidl-gen", "hwbinder.stubs", "android.hidl.base-V1.0-java"]
        pkg = p["name"].split("@")[0]
        deps += [r for r in hidl_roots if pkg == r or pkg.startswith(r + ".")]
    if t == "aidl_interface":
        deps.append("aidl")
        backend = p.get("backend") if isinstance(p.get("backend"), dict) else {}
        wanted = mode.split(":", 1)[1] if mode.startswith("aidl:") else None

        def enabled(b, default):
            if wanted:
                return wanted == b
            v = backend.get(b)
            return v.get("enabled", default) if isinstance(v, dict) else default
        java = backend.get("java") if isinstance(backend.get("java"), dict) else {}
        if enabled("java", True) and not java.get("sdk_version"):
            deps.append("framework")
        if enabled("cpp", True):
            deps += ["libbinder", "libutils"]
        if enabled("ndk", True):
            deps.append("libbinder_ndk")
        if enabled("rust", False):
            # SourceProviderDeps in r1 build/aidl_rust_source_provider.go
            deps += ["libbinder_rs", "libstatic_assertions", "libasync_trait"]
    if t == "sysprop_library":
        deps += ["sysprop_java", "sysprop_cpp", "libbase", "liblog"]
    if t.startswith("python_"):
        deps += ["py3-stdlib", "py3-launcher-autorun"]
    if t.startswith("rust_"):
        deps += ["libstd", "libcore"]
    # Host tools of the r1 apex, classpath fragment and compat config rules
    # (apex/builder.go, java/hiddenapi_modular.go, java/classpath_fragment.go,
    # java/platform_compat_config.go). An APEX built from source also
    # signs its container with signapk.
    if t in ("apex", "override_apex") and not metadata:
        deps += ["apexer", "avbtool", "e2fsdroid", "merge_zips", "mke2fs", "resize2fs",
                 "sefcontext_compile", "make_f2fs", "sload_f2fs", "make_erofs", "soong_zip",
                 "zipalign", "aapt2", "zip2zip", "jsonmodify", "conv_apex_manifest",
                 "conv_linker_config", "deapexer", "debugfs_static", "apex_sepolicy_tests",
                 "dexdeps", "signapk"]
        if p.get("compressible") is True:
            deps.append("apex_compression_tool")
    if t == "bootclasspath_fragment":
        deps += ["hiddenapi", "generate_hiddenapi_lists", "signature_patterns",
                 "verify_overlaps", "metalava", "conv_classpaths_proto"]
    if t == "systemserverclasspath_fragment":
        deps.append("conv_classpaths_proto")
    if t == "platform_compat_config":
        deps.append("process-compat-config")
    if CC_TYPES.match(t) and device and not t.startswith("cc_prebuilt") and t != "cc_defaults":
        deps += ["libc", "libm", "libdl", "libc++", "crtbegin_so", "crtend_so", "crtbegin_dynamic",
                 "crtend_android", "libclang_rt.builtins"]
    return deps


def closure(modules, roots, types, prune=(), present=lambda d: False):
    hidl_roots = [n for n, ms in modules.items() if any(m["type"] == "hidl_package_root" for m in ms)]

    def merged(m, stack=()):
        p = dict(m["props"])
        for d in flatten(p.get("defaults")):
            if d in stack:
                continue
            for dm in modules.get(d, []):
                if "defaults" in dm["type"]:
                    for k, v in merged(dm, stack + (d,)).items():
                        if k != "name":
                            p[k] = add(v, p.get(k)) if k in p else v
        return p

    def pruned(m):
        return any(m["dir"] == x or m["dir"].startswith(x + "/") for x in prune)

    def choose(name):
        defs = [m for m in modules.get(name, [])
                if not VENDOR_ONLY.match(types.get(m["type"], m["type"])) and not pruned(m)]
        # Soong prefers the source module present in the checkout and falls
        # back to a prebuilt with the same name otherwise.
        here = [m for m in defs if present(m["dir"])]
        if here:
            return [m for m in here if not PREBUILT.search(m["type"])] or here
        return [m for m in defs if PREBUILT.search(m["type"])] or defs

    # APEX packaging reads the license metadata behind NDK stubs (see the docstring).
    licenses = any(m["type"] in ("apex", "override_apex") for r in roots for m in modules.get(r, []))
    parents = {r: None for r in roots}
    chosen, paths, missing = {}, {}, {}
    # metadata: reached through an NDK stub only for its license metadata.
    visited = {(r, "full", False) for r in roots}
    queue = collections.deque((r, "full", False) for r in roots)
    while queue:
        name, mode, metadata = queue.popleft()
        defs = chosen[name] = choose(name)
        if mode == "stub":
            continue
        for m in defs:
            t = types.get(m["type"], m["type"])
            if TEST_TYPES.search(t) and name not in roots:
                continue
            props = merged(m)
            if t == "aidl_interface" and mode.startswith("aidl:"):
                b = props.get("backend") if isinstance(props.get("backend"), dict) else {}
                props = {k: v for k, v in props.items() if k != "backend"}
                if isinstance(b.get(mode[5:]), dict):
                    props["backend"] = {mode[5:]: b[mode[5:]]}
            if t == "java_sdk_library" and mode == "sdklib":
                # Clients compiled against an SDK use the generated stubs: metalava
                # reads the sources and the compile classpath, not the implementation.
                keep = ("srcs", "libs", "stub_only_libs", "api_srcs", "aidl", "sdk_version")
                props = {k: v for k, v in props.items() if k in keep}
                props["tools"] = ["metalava"]
            cc = bool(CC_TYPES.match(t))
            ndk = cc and bool(props.get("sdk_version"))
            in_apex = any(a != "//apex_available:platform" for a in flatten(props.get("apex_available")))
            refs = []
            walk({k: v for k, v in props.items() if k not in ("name", "defaults")}, None, refs)
            for d in implicit(t, props, hidl_roots, mode, metadata):
                refs.append((d[0], d[1], "implicit") if isinstance(d, tuple) else ("module", d, "implicit"))
            sdk = props.get("sdk_version")
            for kind, ref, key in refs:
                if kind == "path":
                    paths.setdefault(ref, name)
                    continue
                dep = ref_name(ref)
                if not dep or dep == name:
                    continue
                target = resolve(dep, modules)
                if target is None:
                    missing.setdefault(dep, name)
                    continue
                tdefs = modules.get(target, [])
                nmode, nmeta = "full", metadata
                if any(x["type"] == "aidl_interface" for x in tdefs):
                    bm = re.search(r"-(java|ndk|cpp|rust)(-source)?$", dep)
                    if bm:
                        nmode = "aidl:" + bm.group(1)
                    elif key == "imports" and mode.startswith("aidl:"):
                        nmode = mode
                if key in ("libs", "uses_libs", "optional_uses_libs", "stub_only_libs") and \
                        isinstance(sdk, str) and sdk not in ("", "core_platform", "none") and \
                        any(x["type"] == "java_sdk_library" for x in tdefs):
                    nmode = "sdklib"
                if re.search(r"\.stubs(\.|$)", dep) and any(x["type"] == "java_sdk_library" for x in tdefs):
                    # A named stubs library of a java_sdk_library is generated by metalava.
                    nmode = "sdklib"
                if cc and key in CC_LINK:
                    if ndk and any(x["type"] == "ndk_library" for x in tdefs):
                        # NDK stub generated from the symbol file; under an APEX
                        # its license metadata reaches the implementing library.
                        nmode = "full" if licenses else "stub"
                        nmeta = nmeta or licenses
                    elif in_apex and any("stubs" in x["props"] for x in tdefs):
                        nmode = "stub"  # APEX variants link against platform stubs
                parents.setdefault(target, name)
                if (target, nmode, nmeta) not in visited:
                    visited.add((target, nmode, nmeta))
                    queue.append((target, nmode, nmeta))
    return parents, paths, missing, chosen


def analyze(tree, projects, roots, have=(), prune=()):
    projects = sorted(projects, key=len, reverse=True)
    have = set(have)

    def project_of(d):
        return next((p for p in projects if d == p or d.startswith(p + "/")), None)

    modules, errors = load(tree)
    types = {n: m["props"]["module_type"] for n, ms in modules.items() for m in ms
             if m["type"] == "soong_config_module_type" and isinstance(m["props"].get("module_type"), str)}
    parents, paths, missing, chosen = closure(modules, roots, types, prune, lambda d: project_of(d) in have)
    need = collections.defaultdict(list)
    for name in parents:
        for m in chosen.get(name, []):
            if project_of(m["dir"]):
                need[project_of(m["dir"])].append(name)
    for path, who in paths.items():
        if project_of(path):
            node = f"<include_dirs {path}>"
            parents.setdefault(node, who)
            need[project_of(path)].append(node)

    def chain(n):
        out = []
        while n is not None and len(out) < 80:
            out.append(n)
            n = parents.get(n)
        return list(reversed(out))
    report = {"modules": len(parents), "parse_errors": errors, "unresolved": missing, "projects": {}}
    for p in sorted(need):
        first = min(need[p], key=lambda n: len(chain(n)))
        report["projects"][p] = {"have": p in have, "modules": len(need[p]), "chain": chain(first)}
    return report


# ---------------------------------------------------------------- Commands

def manifest_projects(manifest):
    root = ET.parse(manifest).getroot()
    default = root.find("default").get("revision")
    return [(p.get("path", p.get("name")), p.get("name"), p.get("revision", default))
            for p in root.findall("project")]


def fetch_one(dest, path, name, revision):
    target = dest / path
    if (target / ".done").exists():
        return None
    shutil.rmtree(target, ignore_errors=True)
    target.parent.mkdir(parents=True, exist_ok=True)
    tag = revision.removeprefix("refs/tags/")
    steps = [["git", "clone", "-q", "--filter=blob:none", "--depth=1", "--no-checkout", "--sparse", "-b", tag,
              f"https://android.googlesource.com/{name}", str(target)],
             ["git", "-C", str(target), "sparse-checkout", "set", "--no-cone", "*.bp"],
             ["git", "-C", str(target), "checkout", "-q"]]
    for step in steps:
        r = subprocess.run(step, capture_output=True, text=True)
        if r.returncode:
            return f"{path}: {r.stderr.strip()}"
    shutil.rmtree(target / ".git")
    (target / ".done").touch()
    return None


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    f = sub.add_parser("fetch")
    f.add_argument("manifest", type=Path)
    f.add_argument("dest", type=Path)
    f.add_argument("--jobs", type=int, default=16)
    c = sub.add_parser("closure")
    c.add_argument("tree", type=Path)
    c.add_argument("manifest", type=Path)
    c.add_argument("--root", action="append", required=True)
    c.add_argument("--have", type=Path, help="project paths already in the checkout, one per line")
    c.add_argument("--prune", action="append", default=[])
    c.add_argument("--json", type=Path)
    args = ap.parse_args()
    if args.cmd == "fetch":
        projects = manifest_projects(args.manifest)
        with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
            failures = [r for r in pool.map(lambda p: fetch_one(args.dest, *p), projects) if r]
        print(f"projects={len(projects)} failures={len(failures)}")
        for failure in failures:
            print(failure, file=sys.stderr)
        sys.exit(1 if failures else 0)
    have = [l.split()[0] for l in open(args.have) if l.strip()] if args.have else []
    report = analyze(args.tree, [p for p, _, _ in manifest_projects(args.manifest)], args.root, have, args.prune)
    if args.json:
        args.json.write_text(json.dumps(report, indent=1, ensure_ascii=False))
    absent = [p for p, v in report["projects"].items() if not v["have"]]
    print(f"modules={report['modules']} projects={len(report['projects'])} absent={len(absent)} "
          f"unresolved={len(report['unresolved'])} parse_errors={len(report['parse_errors'])}")
    for p in absent:
        print(p, " <- ", " -> ".join(report["projects"][p]["chain"]))


if __name__ == "__main__":
    main()
