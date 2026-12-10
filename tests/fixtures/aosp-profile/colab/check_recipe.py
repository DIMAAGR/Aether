#!/usr/bin/env python3
"""Exercise selection against a saved r1 export and the original Android Ninja."""
import argparse
import closure
import json
from contextlib import contextmanager
from pathlib import Path
import shutil
import subprocess
import tempfile
import xml.etree.ElementTree as ET
import zipfile

from export import index, inspect, inspect_apex, revisions, save, save_apex
from inputs import APEXES, APPS, CLOSURE, additions, select
from car_sdk import CAR, CAR_REV, JAR, MARKER, MODULE, UI_AAR, prepare
import workspace


@contextmanager
def rejects(message):
    try:
        yield
    except ValueError as err:
        assert message in str(err), err
    else:
        raise AssertionError(f"expected rejection: {message}")


def check_car(work, resolved, sdk_jar):
    tree = work / "aosp"
    out = tree / "out/dist/com.android.art.apex"
    out.parent.mkdir(parents=True)
    out.write_bytes(b"existing output")
    original = out.stat()
    with rejects("unexpected public API"):
        prepare(tree, resolved, lambda: b"wrong jar")
    assert not (tree / MODULE).exists()
    prepare(tree, resolved, sdk_jar.read_bytes)
    car = tree / CAR
    assert not car.exists()
    car.mkdir(parents=True)
    bp = car / "Android.bp"
    bp.write_text("existing synchronized sources")
    sources = ET.parse(resolved)
    project = ET.SubElement(sources.getroot(), "project", path=CAR, revision="0" * 40)
    legacy = work / "251.xml"
    sources.write(legacy)
    with rejects("unexpected synchronized"):
        prepare(tree, legacy)
    project.set("revision", CAR_REV)
    sources.write(legacy)
    marker = car / ".find-ignore"
    marker.write_text("user file")
    with rejects("foreign Car finder marker"):
        prepare(tree, legacy)
    marker.unlink()

    def offline():
        raise AssertionError("attempted a second SDK download")

    prepare(tree, legacy, offline)
    before = marker.stat()
    prepare(tree, legacy, offline)
    assert marker.read_bytes() == MARKER and marker.stat().st_mtime_ns == before.st_mtime_ns
    assert out.stat().st_ino == original.st_ino and out.stat().st_mtime_ns == original.st_mtime_ns
    assert bp.read_text() == "existing synchronized sources"
    (tree / MODULE / JAR).write_bytes(b"modified")
    with rejects("unexpected public API"):
        prepare(tree, legacy, offline)
    print("fresh and synchronized profiles, offline retry, source/output preservation and invalid inputs verified")


# Diagnostics copied from the Colab plan logs of 8 December 2026.
LOG = """\x1b[31merror:\x1b[0m packages/modules/Bluetooth/system/pdl/hci/Android.bp:62:8: module "gd_hci_packets_python3_gen": cmd: unknown location label ":pdlc" is not in srcs, out, tools or tool_files.
error: packages/modules/Bluetooth/system/pdl/hci/Android.bp:62:8: module "gd_hci_packets_python3_gen": cmd: unknown location label ":pdl_python_generator" is not in srcs, out, tools or tool_files.
internal error: panic in GenerateBuildActions for module "microdroid_gki-android14-6.1-pkvm_experimental_kernel_signed" variant "android_arm64_armv8-a"
FAILED: out/soong/build.aether_m05_arm64.ninja
fatal errors encountered
"""


THREAD = "THREAD_NETWORK_PRIVILEGED"
LINT_MESSAGE = (f'Cannot find permission field for "android.permission.{THREAD}" required by method '
                "android.net.thread.ThreadNetworkController.leave(java.util.concurrent.Executor, "
                "android.os.OutcomeReceiver<java.lang.Void,android.net.thread.ThreadNetworkException>) (may be hidden or removed)")
LINT_ENTRY = ("MissingPermission: android.net.thread.ThreadNetworkController#leave(java.util.concurrent.Executor, "
              "android.os.OutcomeReceiver<java.lang.Void,android.net.thread.ThreadNetworkException>):\n    " + LINT_MESSAGE + "\n")
UPSTREAM_BASELINE = ("// Baseline format: 1.0\nBannedThrow: android.net.Foo#bar():\n"
                     "    Methods must not mention RuntimeException subclasses in throws clauses\n")
DEST = "packages/modules/Connectivity/framework-t/api/module-lib-lint-baseline.txt"


def lint_log(tree, error=LINT_MESSAGE + " [MissingPermission]", failed="everything/api_lint.timestamp"):
    sandbox = tree / "out/soong/.temp/sbox/414062129b46/out/api_lint_baseline.txt"
    return f"""[ 98% 6126/6189] //packages/modules/Connectivity/framework-t:x metalava merged [common]
FAILED: out/soong/.intermediates/packages/modules/Connectivity/framework-t/x/android_common/{failed} out/x.srcjar
out/host/linux-x86/bin/sbox --sandbox-path out/soong/.temp --output-dir out/x --manifest out/x.textproto --write-if-changed
packages/modules/Connectivity/thread/framework/java/android/net/thread/ThreadNetworkController.java:569: error: {error}
Error: metalava detected the following problems:
packages/modules/Connectivity/thread/framework/java/android/net/thread/ThreadNetworkController.java:569: error: {error}
metalava wrote updated baseline to {sandbox}
************************************************************
       (cd $ANDROID_BUILD_TOP && cp \\
       "out/soong/.intermediates/packages/modules/Connectivity/framework-t/x/android_common/everything/api_lint_baseline.txt" \\
       "{DEST}")
************************************************************
exit status 255
ninja: build stopped: subcommand failed.
"""


def check_baselines(work):
    tree = work / "lint/aosp"
    state = work / "lint/state"
    state.mkdir(parents=True)
    project = tree / "packages/modules/Connectivity"
    (project / "framework-t/api").mkdir(parents=True)
    (tree / DEST).write_text(UPSTREAM_BASELINE)
    git = ["git", "-c", "user.name=fixture", "-c", "user.email=fixture@invalid", "-C", project]
    subprocess.run([*git, "init", "-q"], check=True)
    subprocess.run([*git, "add", "."], check=True)
    subprocess.run([*git, "commit", "-q", "-m", "upstream"], check=True)
    api = tree / "frameworks/base/core/api"
    api.mkdir(parents=True)
    for name in ("", "system-", "module-lib-"):
        (api / f"{name}current.txt").write_text("package android {\n\n  public static final class Manifest.permission {\n"
                                                + (f'    field @FlaggedApi("com.android.net.thread.platform.flags.thread_enabled_platform") '
                                                   f'public static final String {THREAD} = "android.permission.{THREAD}";\n'
                                                   if name == "system-" else "")
                                                + '    field public static final String INTERNET = "android.permission.INTERNET";\n'
                                                + "  }\n\n}\n")

    def sdk(*names):
        for jar in workspace.SDK_JARS:
            (tree / jar).parent.mkdir(parents=True, exist_ok=True)
            with zipfile.ZipFile(tree / jar, "w") as archive:
                archive.writestr(workspace.PERMISSION_CLASS, b"".join(b"\x01" + len(n).to_bytes(2, "big") + n.encode() for n in names))

    sdk("INTERNET")
    updated = tree / "out/soong/.temp/sbox/414062129b46/out/api_lint_baseline.txt"
    updated.parent.mkdir(parents=True)
    updated.write_text(UPSTREAM_BASELINE + "\n" + LINT_ENTRY)
    log = work / "lint/build.log"
    for text, message in ((lint_log(tree, failed="javac/x.jar"), "other than API lint"),
                          (lint_log(tree, error="Missing nullability on method `x` [MissingNullability]"), "outside the flagged-permission"),
                          (lint_log(tree, error=LINT_MESSAGE.replace(THREAD, "INTERNET") + " [MissingPermission]"), "not a flagged")):
        log.write_text(text)
        with rejects(message):
            workspace.extend_baselines(tree, state, log)
    log.write_text(lint_log(tree))
    sdk("INTERNET", THREAD)
    with rejects("exists in the published SDK"):
        workspace.extend_baselines(tree, state, log)
    sdk("INTERNET")
    updated.write_text(UPSTREAM_BASELINE + "\n" + LINT_ENTRY + "\nMissingPermission: android.net.Foo#baz():\n    unreported\n")
    with rejects("differs from the reported"):
        workspace.extend_baselines(tree, state, log)
    updated.write_text(UPSTREAM_BASELINE + "\n" + LINT_ENTRY)
    assert (tree / DEST).read_text() == UPSTREAM_BASELINE and not (state / workspace.BASELINES).exists()
    workspace.extend_baselines(tree, state, log)
    assert (tree / DEST).read_text() == UPSTREAM_BASELINE + "\n" + LINT_ENTRY + "\n"
    with rejects("already extended"):
        workspace.extend_baselines(tree, state, log)
    status = ["packages/modules/Connectivity\t M framework-t/api/module-lib-lint-baseline.txt"]
    workspace.check_status(tree, state, status)
    with rejects("missing"):
        workspace.check_status(tree, state, [])
    with (tree / DEST).open("a") as f:
        f.write("MissingPermission: android.net.Foo#baz():\n    later\n")
    with rejects("baseline differs from record"):
        workspace.check_status(tree, state, status)
    print("API lint baselines extended only for flagged permissions absent from the published SDK")


def check_r8(work):
    """R8 library jars appended to the pinned system server rules, and nothing else."""
    tree = work / "r8/aosp"
    state = work / "r8/state"
    state.mkdir(parents=True)
    rules = tree / workspace.R8_RULES
    common = rules.parent.parent
    rules.parent.mkdir(parents=True)
    rules.write_bytes(b"-keep class * extends com.android.server.SystemService { *; }\n")
    (rules.parent / "Android.bp").write_text('filegroup { srcs: ["system-api.pro", "system-server.pro"] }\n')
    deps = tree / workspace.R8_DEPS_BP
    deps.parent.mkdir(parents=True)
    deps.write_text("non_updatable_api_deps_on_modules = [\n"
                    + "".join(f'    "{n}",\n' for n in workspace.R8_DEPS) + "]\n")
    for project in (common, tree / "frameworks/base"):
        git = ["git", "-c", "user.name=fixture", "-c", "user.email=fixture@invalid", "-C", project]
        subprocess.run([*git, "init", "-q"], check=True)
        subprocess.run([*git, "add", "."], check=True)
        subprocess.run([*git, "commit", "-q", "-m", "upstream"], check=True)
    for jar in workspace.R8_DEPS.values():
        (tree / jar).parent.mkdir(parents=True, exist_ok=True)
        (tree / jar).write_bytes(jar.encode())
    pinned = workspace.R8_PINNED
    with rejects("differs from r1"):
        workspace.apply_r8(tree, state)
    workspace.R8_PINNED = {workspace.R8_RULES: workspace.sha256(rules.read_bytes()),
                           "packages/modules/common/proguard/Android.bp":
                               workspace.sha256((rules.parent / "Android.bp").read_bytes())}
    try:
        upstream = rules.read_bytes()
        rules.write_bytes(upstream + b"-dontwarn **\n")
        with rejects("modified upstream file"):
            workspace.apply_r8(tree, state)
        rules.write_bytes(upstream)
        deps.write_text(deps.read_text().replace('    "sdk_system_current_android",\n', ""))
        with rejects("modified upstream file"):
            workspace.apply_r8(tree, state)
        deps.write_bytes(subprocess.check_output(["git", "-C", tree / "frameworks/base", "show", "HEAD:api/Android.bp"]))
        workspace.apply_r8(tree, state)
        patched = rules.read_bytes()
        assert patched.startswith(upstream) and patched.count(b"-libraryjars ../../../../prebuilts/sdk/current/") == 3
        assert b"dontwarn" not in patched and b"ignorewarnings" not in patched
        workspace.apply_r8(tree, state)  # idempotent on resume
        assert rules.read_bytes() == patched
        status = [f"packages/modules/common\t M {Path(workspace.R8_RULES).relative_to('packages/modules/common')}"]
        workspace.check_status(tree, state, status)
        rules.write_bytes(patched + b"-dontwarn **\n")
        with rejects("R8 rules differ from record"):
            workspace.check_status(tree, state, status)
        with rejects("modified upstream file"):
            workspace.apply_r8(tree, state)
        rules.write_bytes(patched)
        jar = tree / next(iter(workspace.R8_DEPS.values()))
        jar.write_bytes(b"other jar")
        with rejects("differs from the checkout"):
            workspace.apply_r8(tree, state)
        jar.write_bytes(next(iter(workspace.R8_DEPS.values())).encode())
    finally:
        workspace.R8_PINNED = pinned
    print("R8 library jars appended only to the pinned system server rules")
    return workspace.load_r8(state)


def check_workspace(work):
    tree = work / "ws/aosp"
    state = work / "ws/state"
    for d in ("packages/modules/Bluetooth/system/pdl/hci", "packages/modules/Virtualization/microdroid",
              "frameworks/base/core", "packages/modules/Permission/PermissionController/tests"):
        (tree / d).mkdir(parents=True)
    state.mkdir()
    (tree / "packages/modules/Virtualization/microdroid/Android.bp").write_text(
        'avb_add_hash_footer {\n    name: "microdroid_gki-android14-6.1-pkvm_experimental_kernel_signed",\n}\n')
    (tree / "frameworks/base/AconfigFlags.bp").write_text('java_aconfig_library {\n    name: "com.android.input.flags-aconfig-java",\n}\n')
    listing = tree / "out/.module_paths/Android.bp.list"
    listing.parent.mkdir(parents=True)
    listing.write_text("packages/modules/Virtualization/microdroid/Android.bp\nframeworks/base/Android.bp\n")
    log = work / "soong.log"
    log.write_text(LOG)
    workspace.prune(tree, state, log)
    assert set(workspace.load_pruned(state)) == {"packages/modules/Bluetooth/system/pdl/hci",
                                                 "packages/modules/Virtualization/microdroid"}
    with rejects("unresolved"):
        workspace.prune(tree, state, log)
    for line in ('internal error: panic in GenerateBuildActions for module "com.android.input.flags-aconfig-java" variant "android_common"',
                 "error: build/make/core/Android.bp:1:1: x", "error: frameworks/base/packages/SettingsLib/Foo/Android.bp:1:1: x",
                 "build/make/core/tasks/tools/compatibility.mk:87: error: writing to readonly directory", "ninja: error: loading",
                 'internal error: panic in GenerateBuildActions for module "absent" variant "android_common"'):
        log.write_text(line + "\nFAILED: out/soong/build.ninja\n")
        with rejects("unresolved"):
            workspace.prune(tree, state, log)
    log.write_text("error: packages/modules/Permission/PermissionController/tests/Android.bp:3:1: x\n")
    workspace.prune(tree, state, log)
    log.write_text("FAILED: out/soong/build.ninja\nfatal errors encountered\n")
    with rejects("unresolved"):
        workspace.prune(tree, state, log)
    status = [f"{d}\t?? .find-ignore" for d in ("packages/modules/Bluetooth/system/pdl/hci",)]
    with rejects("missing"):
        workspace.check_status(tree, state, status)
    status = [f"{p.rsplit('/', 1)[0]}\t?? {p.rsplit('/', 1)[1]}" for p in
              (f"{d}/.find-ignore" for d in workspace.load_pruned(state))]
    workspace.check_status(tree, state, status)
    with rejects("unexpected checkout"):
        workspace.check_status(tree, state, status + ["frameworks/base\t M core/Foo.java"])
    workspace.unprune(tree, state, "packages/modules/Permission/PermissionController/tests")
    assert not (tree / "packages/modules/Permission/PermissionController/tests/.find-ignore").exists()
    resolved = work / "ws/resolved.xml"
    ET.ElementTree(ET.Element("manifest")).write(resolved)
    workspace.publish_product(tree, resolved)
    workspace.publish_product(tree, resolved)
    (tree / workspace.PRODUCT_DIR / "AndroidProducts.mk").write_text("changed")
    with rejects("modified product"):
        workspace.publish_product(tree, resolved)
    ET.ElementTree(ET.fromstring('<manifest><project path="device/aether"/></manifest>')).write(resolved)
    with rejects("overlaps"):
        workspace.publish_product(tree, resolved)
    print("consumer pruning, protected directories, checkout status and local product verified")


def check_closure(work):
    """Exercise the static closure on a synthetic tree with one project per rule."""
    files = {
        "app/Android.bp": 'android_app { name: "App", sdk_version: "system_current", static_libs: ["Lib"], '
                          'jni_libs: ["libjni"] }',
        "lib/Android.bp": 'lib_defaults = ["Dep"]\n'
                          'java_defaults { name: "lib-defaults", static_libs: lib_defaults }\n'
                          'java_library { name: "Lib", defaults: ["lib-defaults"], sdk_version: "system_current", '
                          'libs: ["Sdk"], srcs: [":gen", "a.java"], static_libs: select(soong_config_variable("a", "b"), '
                          '{ "x": ["Sel"], default: [] }) }\n'
                          'genrule { name: "gen", tools: ["tool"], cmd: "$(location tool) > $(out)", out: ["a.java"] }',
        "lib/sub/Android.bp": 'java_library { name: "Dep", srcs: ["Dep.aidl"], libs: lib_defaults_unknown }',
        "sdk/Android.bp": 'java_sdk_library { name: "Sdk", srcs: [":sdk-src"], static_libs: ["Impl"] }\n'
                          'filegroup { name: "sdk-src", srcs: ["S.java"] }',
        "impl/Android.bp": 'java_library { name: "Impl" }',
        "sel/Android.bp": 'java_library { name: "Sel", sdk_version: "current" }',
        "tool/Android.bp": 'cc_binary_host { name: "tool", include_dirs: ["hdr/include"], '
                           'target: { windows: { static_libs: ["libwin"] } } }',
        "hdr/include/x.h": "",
        "win/Android.bp": 'cc_library { name: "libwin" }',
        "jni/Android.bp": 'cc_library_shared { name: "libjni", sdk_version: "current", shared_libs: ["libandroid"] }',
        "ndk/Android.bp": 'ndk_library { name: "libandroid", symbol_file: "a.map.txt" }\n'
                          'cc_library_shared { name: "libandroid", shared_libs: ["libplatform"] }',
        "platform/Android.bp": 'cc_library_shared { name: "libplatform" }',
        "aidltool/Android.bp": 'cc_binary_host { name: "aidl" }',
        "metalava/Android.bp": 'java_binary_host { name: "metalava" }',
        "tests/Android.bp": 'android_test { name: "AppTests", static_libs: ["Lib"] }',
    }
    tree = work / "closure"
    for path, text in files.items():
        (tree / path).parent.mkdir(parents=True, exist_ok=True)
        (tree / path).write_text(text + "\n")
    projects = ["app", "lib", "sdk", "impl", "sel", "tool", "hdr", "win", "jni", "ndk", "platform",
                "aidltool", "metalava", "tests"]
    report = closure.analyze(tree, projects, ["App"], have=["app"])
    assert not report["parse_errors"], report["parse_errors"]
    found = set(report["projects"])
    # Implementation of an SDK library, the platform behind an NDK stub, a
    # Windows-only branch and tests stay out; the rest is reached.
    assert found == {"app", "lib", "sdk", "sel", "tool", "hdr", "jni", "ndk", "aidltool", "metalava"}, found
    assert report["projects"]["hdr"]["chain"] == ["App", "Lib", "gen", "tool", "<include_dirs hdr/include>"]
    assert not report["projects"]["lib"]["have"] and report["projects"]["app"]["have"]
    print(f"static closure reached {len(found)} projects; SDK implementation, NDK platform, Windows and tests excluded")

    # An APEX reaches its apps, classpath fragments, prebuilts, key and the host
    # tools of the r1 apex and hiddenapi rules; compression only when declared.
    apex = {
        "mod/Android.bp": 'apex { name: "com.example", apps: ["App"], bootclasspath_fragments: ["bcp"], '
                          'systemserverclasspath_fragments: ["ssc"], prebuilts: ["info"], key: "com.example.key", '
                          'certificate: ":com.example.cert", compat_configs: ["compat"] }\n'
                          'apex_key { name: "com.example.key", public_key: "k.avbpubkey", private_key: "k.pem" }\n'
                          'android_app_certificate { name: "com.example.cert", certificate: "c" }',
        "frag/Android.bp": 'bootclasspath_fragment { name: "bcp", contents: ["fw"], api: { stub_libs: ["fw"] } }\n'
                           'systemserverclasspath_fragment { name: "ssc", contents: ["svc"] }\n'
                           'java_library { name: "fw", sdk_version: "module_current" }\n'
                           'java_library { name: "svc", sdk_version: "system_server_current" }\n'
                           'platform_compat_config { name: "compat", src: ":fw" }',
        "info/Android.bp": 'prebuilt_etc { name: "info", src: "i.pb" }',
    }
    tools = ["apexer", "avbtool", "e2fsdroid", "merge_zips", "mke2fs", "resize2fs", "sefcontext_compile",
             "make_f2fs", "sload_f2fs", "make_erofs", "soong_zip", "zipalign", "aapt2", "zip2zip", "jsonmodify",
             "conv_apex_manifest", "conv_linker_config", "deapexer", "debugfs_static", "apex_sepolicy_tests",
             "dexdeps", "signapk", "hiddenapi", "generate_hiddenapi_lists", "signature_patterns",
             "verify_overlaps", "conv_classpaths_proto", "process-compat-config", "apex_compression_tool"]
    for path, text in apex.items():
        (tree / path).parent.mkdir(parents=True, exist_ok=True)
        (tree / path).write_text(text + "\n")
    (tree / "hosttools/Android.bp").parent.mkdir(parents=True, exist_ok=True)
    (tree / "hosttools/Android.bp").write_text("".join(f'cc_binary_host {{ name: "{t}" }}\n' for t in tools))
    report = closure.analyze(tree, projects + ["mod", "frag", "info", "hosttools"], ["com.example"], have=["app"])
    assert not report["parse_errors"], report["parse_errors"]
    assert {"mod", "frag", "info", "hosttools", "app"} <= set(report["projects"]), report["projects"]
    reached = closure.closure(*(lambda m: (m, ["com.example"], {}))(closure.load(tree)[0]))[0]
    assert {"App", "bcp", "ssc", "fw", "svc", "info", "com.example.key", "com.example.cert", "compat"} <= set(reached)
    assert set(tools) - {"apex_compression_tool"} <= set(reached) and "apex_compression_tool" not in reached
    print("APEX closure reached apps, fragments, prebuilts, key, certificate and the r1 host tools")

    # combined_apis creates the merged module SDK stubs that framework links in r1
    # (frameworks/base/api/api.go); a named stubs library is generated by metalava.
    combined = {
        "fwapi/Android.bp": 'combined_apis { name: "apis", defaults: ["crash"], '
                            'bootclasspath: ["art.module.public.api", "framework-a", "framework-location"] }\n'
                            'cr_module { name: "crash", soong_config_variables: { flag: { bootclasspath: ["framework-c"] } } }\n'
                            'java_library { name: "framework", sdk_version: "core_platform", '
                            'static_libs: ["framework-updatable-stubs-module_libs_api"] }',
        "moda/Android.bp": 'java_sdk_library { name: "framework-a", srcs: ["A.java"], static_libs: ["ImplA"] }',
        "modc/Android.bp": 'java_sdk_library { name: "framework-c", srcs: ["C.java"] }',
        "impla/Android.bp": 'java_library { name: "ImplA" }',
    }
    for path, text in combined.items():
        (tree / path).parent.mkdir(parents=True, exist_ok=True)
        (tree / path).write_text(text + "\n")
    modules = closure.load(tree)[0]
    merged, = modules["framework-updatable-stubs-module_libs_api"]
    assert merged["props"]["static_libs"] == ["framework-a.stubs.module_lib", "framework-c.stubs.module_lib"], merged
    report = closure.analyze(tree, projects + ["mod", "frag", "info", "hosttools", "fwapi", "moda", "modc", "impla"],
                             ["framework"], have=["fwapi"])
    assert {"fwapi", "moda", "modc", "metalava"} <= set(report["projects"]) and "impla" not in report["projects"], report
    assert not any(n.startswith(("art.module", "framework-location")) for n in report["unresolved"]), report["unresolved"]
    print("combined_apis stubs reach the module SDK sources through metalava, without the implementations")


def check_r8_libraries(work, ninja):
    """Measure the header jar closure and snapshot the R8 edges on a synthetic graph."""
    import r8_libraries
    tree = work / "r8lib"
    (tree / "out").mkdir(parents=True)
    (tree / "src.java").touch()
    lib = {"framework": "frameworks/base", "ext": "frameworks/base",
           "legacy.core.platform.api.stubs": "build/soong/java/core-libraries", "core-lambda-stubs": "libcore"}
    stubs = "out/soong/.intermediates/packages/modules/A/framework/framework-a.stubs.source.module_lib/android_common/a.srcjar"
    graph = ["rule make", "  command = touch $out", "  description = $desc",
             "rule metalava", "  command = echo metalava && touch $out", "  description = $desc",
             "rule g.android.Error", "  command = echo missing && false",
             f"build {stubs}: metalava src.java",
             "  desc = //packages/modules/A/framework:framework-a.stubs.source.module_lib metalava"]
    for name, directory in lib.items():
        kind = "turbine" if name == "core-lambda-stubs" else "turbine-combined"
        dep = stubs if name == "framework" else "src.java"
        graph += [f"build out/soong/.intermediates/{directory}/{name}/android_common/{kind}/{name}.jar: make {dep}",
                  f"  desc = //{directory}:{name} turbine"]
    roots = []
    for name, directory in r8_libraries.R8_MODULES.items():
        for variant in ("android_common_apex30", "android_common"):
            base = f"out/soong/.intermediates/{directory}/{variant}"
            outs = [f"{base}/dex/{name}.jar"] + [f"{base}/{f}" for f in
                                                ("proguard_dictionary", "proguard_configuration", "proguard_usage.zip")]
            graph += [f"build {' '.join(outs)}: make src.java", f"  desc = //{directory}:{name} r8"]
            if variant == "android_common_apex30":
                for o in outs:
                    (tree / o).parent.mkdir(parents=True, exist_ok=True)
                    (tree / o).write_text("-libraryjars a.jar\n-libraryjars b.jar\n" if o.endswith("configuration") else o)
                roots.append((name, outs[0]))
    graph += [f"build root-{name}: make {jar}" for name, jar in roots]
    (tree / workspace.GRAPH).write_text("\n".join(graph) + "\n")
    (tree / "edges.tsv").write_text("".join(f"root-{n}\troot-{n}\troot-{n}\n" for n, _ in roots))
    r8_libraries.NINJA = str(ninja)
    r8_libraries.snapshot(tree, tree)
    record = json.loads((tree / "r8-before/record.json").read_text())
    assert set(record) == set(r8_libraries.R8_MODULES) and all(
        r["libraryjars"] == ["a.jar", "b.jar"] and "apex30" in r["edge"] and len(r["outputs"]) == 1
        and r["outputs"][0].endswith("/dex/" + n + ".jar") for n, r in record.items()), record
    r8_libraries.measure(tree, tree)
    report = json.loads((tree / "r8-libraries.json").read_text())
    assert report["steps"] == 5 and report["metalava_commands"] == 1 and not report["blocked"], report
    assert report["steps_by_project"]["packages/modules/A"] == 1, report
    assert report["libraries"]["core-lambda-stubs"]["header"].endswith("/turbine/core-lambda-stubs.jar")
    (tree / workspace.GRAPH).write_text("\n".join(graph).replace(f"build {stubs}: metalava", f"build {stubs}: g.android.Error") + "\n")
    try:
        r8_libraries.measure(tree, tree)
    except SystemExit as e:
        assert e.code == 1
    else:
        raise AssertionError("measured a closure with an Error rule")
    assert json.loads((tree / "r8-libraries.json").read_text())["libraries"]["framework"]["error_rules"] == [stubs]
    print("R8 library closure measured without building; Error rule rejected; R8 edges of the APEX snapshotted")

    # rerun: control and r1 library context, outside out/, with the pinned r1 rules.
    (tree / workspace.GRAPH).write_text("\n".join(graph) + "\n")
    r8_libraries.measure(tree, tree)
    with rejects("header jars are not all built"):
        r8_libraries.rerun(tree, tree, tree)
    headers = [v["header"] for v in json.loads((tree / "r8-libraries.json").read_text())["libraries"].values()]
    subprocess.run([str(ninja), "-f", workspace.GRAPH, *headers], cwd=tree, check=True, capture_output=True)
    r8_libraries.measure(tree, tree)
    rules = b"# r1 system server rules\n-keep class Example\n"
    common = tree / "packages/modules/common"
    (common / "proguard").mkdir(parents=True)
    (common / "proguard/system-server.pro").write_bytes(rules + b"-libraryjars ../../../../patched.jar\n")
    git = ["git", "-C", str(common), "-c", "user.name=t", "-c", "user.email=t@t"]
    subprocess.run(["git", "init", "-q", str(common)], check=True)
    (common / "proguard/system-server.pro").write_bytes(rules)
    subprocess.run([*git, "add", "-A"], check=True)
    subprocess.run([*git, "commit", "-qm", "r1"], check=True)
    (common / "proguard/system-server.pro").write_bytes(rules + b"-libraryjars ../../../../patched.jar\n")
    import hashlib
    pinned = r8_libraries.R8_PINNED
    r8_libraries.R8_PINNED = {workspace.R8_RULES: hashlib.sha256(rules).hexdigest()}
    fake = tree / "out/host/linux-x86/bin/r8"
    fake.parent.mkdir(parents=True)
    fake.write_text('#!/bin/bash\nargs=("$@")\nwhile (($#)); do case $1 in\n'
                    '  --output) printf "%s\\n" "${args[@]}" > "$2/classes.dex"; shift;;\n'
                    '  -printmapping|-printusage|-printconfiguration|--deps-file) touch "$2"; shift;;\n'
                    'esac; shift; done\n')
    fake.chmod(0o755)
    jdk = work / "jdk"
    (jdk / "bin").mkdir(parents=True)
    (jdk / "bin/java").write_text('#!/bin/sh\necho "openjdk version 21 (synthetic)" >&2\n')
    (jdk / "bin/java").chmod(0o755)
    sdk = ":".join(r8_libraries.PREBUILT_SDK)
    original = ("rm -rf out/x && out/host/linux-x86/bin/r8 -JXmx1M -JXX:OnError=\"cat hs_err_pid%p.log\" --min-api 30 "
                f"-libraryjars {sdk}:lib.jar -libraryjars trans.jar -include build/make/core/proguard.flags "
                f"-include {workspace.R8_RULES} -injars in.jar --output out/x/dex -printmapping out/x/dict "
                "-printconfiguration out/x/conf -printusage out/x/usage/unused.txt --deps-file out/x/dex/a.d "
                "&& touch out/x/dict")
    for name in r8_libraries.R8_MODULES:
        (tree / "r8-before" / name / "command.sh").write_text(original + "\n")
    try:
        r8_libraries.rerun(tree, tree, jdk)
    finally:
        r8_libraries.R8_PINNED = pinned
    result = json.loads((tree / "r8-after/record.json").read_text())
    lib = {k: v["header"] for k, v in json.loads((tree / "r8-libraries.json").read_text())["libraries"].items()}
    assert not result["system_server_stubs_built"] and result["bootclasspath"][0] == r8_libraries.PREBUILT_SDK[0]
    assert "synthetic" in result["java"]
    for name in r8_libraries.R8_MODULES:
        control = json.loads((tree / "r8-after" / name / "control/args.json").read_text())
        upstream = json.loads((tree / "r8-after" / name / "upstream/args.json").read_text())
        assert r8_libraries.library_lines(control) == [f"{sdk}:lib.jar", "trans.jar"]
        assert r8_libraries.library_lines(upstream) == [
            ":".join(lib[k] for k in ("legacy.core.platform.api.stubs", "core-lambda-stubs", "ext", "framework")),
            f"{r8_libraries.PREBUILT_SDK[0]}:{lib['core-lambda-stubs']}", "lib.jar",
            ":".join(["trans.jar", *workspace.R8_DEPS.values()])], upstream
        assert workspace.R8_RULES in control and workspace.R8_RULES not in upstream
        assert 'OnError=cat hs_err_pid%p.log' in " ".join(control)
        assert all(v["status"] == 0 and v["dex"] for v in result["modules"][name].values())
    copy = tree / "r8-after/system-server.pro"
    assert copy.read_bytes() == rules and not (tree / "out/x").exists()
    print("R8 rerun outside out/: control unchanged, r1 library order of dex.go and the pinned r1 rules")


def check_apex_export(work, exports, expected):
    """Lot export of one APEX: reference, image tree, apexer inputs and tool digests."""
    apex = "com.android.permission"
    edge = expected[apex]
    variant = work / edge
    variant = variant.parent
    (variant / "image.apex/priv-app/PermissionController@X").mkdir(parents=True)
    (variant / "image.apex/priv-app/PermissionController@X/PermissionController.apk").write_bytes(b"apk")
    (variant / "image.apex/apex_manifest.pb").write_bytes(b"pb")
    with zipfile.ZipFile(work / edge, "w") as archive:
        for name in ("apex_payload.img", "apex_pubkey", "apex_manifest.pb", "AndroidManifest.xml"):
            archive.writestr(name, name)
    (variant / f"{apex}.apex.unsigned.copy_commands").write_text("mkdir -p x\n")
    for name in ("file_contexts", "canned_fs_config", "apex_manifest.pb", "NOTICE.html.gz"):
        (variant / name).write_bytes(name.encode())
    tools = work / "out/host/linux-x86/bin"
    tools.mkdir(parents=True)
    import export as export_module
    for tool in export_module.APEX_TOOLS[:-1]:
        (tools / tool).write_bytes(tool.encode())
    try:
        save_apex(work, work, exports, apex, edge)
    except FileNotFoundError:  # a missing host tool stops the export
        pass
    else:
        raise AssertionError("exported without host tool provenance")
    (tools / export_module.APEX_TOOLS[-1]).write_bytes(b"tool")
    link = variant / "image.apex/link"
    link.symlink_to("apex_manifest.pb")
    with rejects("unexpected entry in APEX image"):
        save_apex(work, work, exports, apex, edge)
    link.unlink()
    with rejects("edge differs"):
        save_apex(work, work, exports, apex, expected["com.android.adservices"])
    save_apex(work, work, exports, apex, edge)
    save_apex(work, work, exports, apex, edge)  # an identical export is reused
    directory, = exports.glob(f"*/{apex}/*")
    record = inspect_apex(directory)
    assert record["kind"] == "apex" and set(record["tools"]) == set(export_module.APEX_TOOLS)
    with zipfile.ZipFile(directory / "image.zip") as archive:
        assert archive.namelist() == ["priv-app/", "apex_manifest.pb", "priv-app/PermissionController@X/",
                                      "priv-app/PermissionController@X/PermissionController.apk"]
    with rejects("exports differ from the selected lots"):
        index(exports, work / "resolved.xml", [apex, "PermissionController", "SafetyCenterResources"])
    index(exports, work / "resolved.xml", [apex, "PermissionController"])
    (directory / "canned_fs_config").write_bytes(b"changed")
    with rejects("unexpected digest"):
        inspect_apex(directory)
    print("APEX lot export, image tree, host tool provenance, reuse and lot index verified")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("old", type=Path)
    parser.add_argument("r1", type=Path)
    parser.add_argument("ninja", type=Path)
    parser.add_argument("own_unsigned_apk", type=Path)
    parser.add_argument("car_sdk_jar", type=Path)
    args = parser.parse_args()
    ninja = args.ninja.resolve()
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        extra = work / "additions.xml"
        names = additions(args.old, ET.parse(args.r1).getroot(), extra, [])
        assert len(names) == 15 + len(CLOSURE) and CAR not in names and set(CLOSURE) <= set(names)
        current = ET.parse(args.old)
        # Synthetic resolved revisions only for exercising the comparison.
        for project in ET.parse(extra).getroot():
            project.set("revision", "a" * 40)
            current.getroot().append(project)
        resolved = work / "resolved.xml"
        current.write(resolved)
        revisions(args.old, resolved, extra)
        check_car(work, resolved, args.car_sdk_jar)
        check_workspace(work)
        check_baselines(work)
        r8_record = check_r8(work)
        check_closure(work)
        check_r8_libraries(work, ninja)
        original = current.getroot().find("project")
        original.set("revision", "0" * 40)
        current.write(work / "drift.xml")
        try:
            revisions(args.old, work / "drift.xml", extra)
        except ValueError:
            print("revision drift rejected")
        else:
            raise AssertionError("accepted drift")
        graph = ["rule make", "  command = touch $out", "rule g.android.Error", "  command = echo missing && false",
                 "build unrelated: g.android.Error", f"build car_header: make {MODULE}/{JAR} {UI_AAR}",
                 "build sepolicy_tests.timestamp: make src"]
        apexes = {}
        expected = {}
        for app, (repo, apex) in APPS.items():
            parent = f"out/soong/.intermediates/{repo}/{app}"
            # r1 places some variants below a configuration hash directory.
            suffix = "/e18b8e8d84cb9f664aa09a397b08c165" if app == "PermissionController" else ""
            good = f"{parent}/android_common_apex30{suffix}/{app}-unsigned.apk"
            other = f"{parent}/android_common/{app}-unsigned.apk"
            dep = "car_header" if app == "PermissionController" else "src"
            graph.extend([f"build {p}: make {dep}" for p in (good, other)])
            apexes.setdefault(apex, []).append(good)
            expected[app] = good
        for apex, paths in apexes.items():
            # The signed APEX builds its members and runs apex_sepolicy_tests as a validation.
            # As with the APKs, r1 can place the output below a configuration hash directory.
            hashed = "/0123456789abcdef0123456789abcdef" if apex == "com.android.extservices" else ""
            signed = f"out/soong/.intermediates/{APEXES[apex]}/{apex}/android_common_{apex}{hashed}/{apex}.apex"
            graph.append(f"build {signed}: make " + " ".join(paths) + " |@ sepolicy_tests.timestamp")
            graph.append(f"build {apex}: phony {signed}")
            expected[apex] = signed
        graph_file = work / "build.ninja"
        contents = "\n".join(graph) + "\n"
        # Source inputs exist in a checkout; only the absent provider below is missing.
        for source in ("src", f"{MODULE}/{JAR}", UI_AAR, "unrelated.aar"):
            (work / source).parent.mkdir(parents=True, exist_ok=True)
            (work / source).touch()
        graph_file.write_text(contents.replace(UI_AAR, "unrelated.aar"))
        with rejects("missing public Car SDK"):
            select(ninja, "build.ninja", work)
        graph_file.write_text(contents.replace("build car_header: make", "build car_header: g.android.Error"))
        with rejects("PermissionController: Soong Error rule"):
            select(ninja, "build.ninja", work)
        # One plan must name every blocked package, not only the first.
        assert "build src:" not in contents
        graph_file.write_text(contents.replace("build car_header: make", "build car_header: g.android.Error")
                              + "build src: g.android.Error\n")
        roots = ", ".join(APEXES)
        with rejects(f"{roots}, PermissionController, SafetyCenterResources, ExtServices-sminus, AdServicesApk, "
                     "SdkSandbox: Soong Error rule"):
            select(ninja, "build.ninja", work)
        # A host tool invoked by path without its provider has neither rule nor file.
        tool = "out/host/linux-x86/bin/manifest-merger"
        graph_file.write_text(contents.replace("build car_header: make", f"build car_header: make {tool}")
                              .replace(": make src", f": make src | {tool}"))
        with rejects(f"{roots}, PermissionController, SafetyCenterResources, ExtServices-sminus, AdServicesApk, "
                     "SdkSandbox: Soong Error rule or missing input"):
            select(ninja, "build.ninja", work)
        # A validation that only the signed APEX runs is part of its closure.
        tool = "out/host/linux-x86/bin/apex_sepolicy_tests"
        graph_file.write_text(contents.replace("build sepolicy_tests.timestamp: make src",
                                               f"build sepolicy_tests.timestamp: make src {tool}"))
        with rejects(f"{roots}: Soong Error rule or missing input"):
            select(ninja, "build.ninja", work)
        # An Error rule reached only through a validation inside the closure, as clang-tidy
        # outputs of a stub library are, is rejected and its printed chain passes the validation.
        graph_file.write_text(contents.replace("build sepolicy_tests.timestamp: make src",
                                               "build sepolicy_tests.timestamp: make src |@ stub.tidy")
                              + "build stub.tidy: g.android.Error\n")
        import contextlib
        with tempfile.TemporaryFile("w+") as chains:  # subprocess output needs a real file
            with contextlib.redirect_stderr(chains), rejects(f"{roots}: Soong Error rule or missing input"):
                select(ninja, "build.ninja", work)
            chains.seek(0)
            text = chains.read()
        assert "    sepolicy_tests.timestamp\n    stub.tidy\n" in text, text
        duplicate = expected["com.android.adservices"].replace("android_common_com", "android_common_other_com")
        graph_file.write_text(contents + f"build {duplicate}: make src\n")
        with rejects(f"outputs named com.android.adservices.apex: {sorted([duplicate, expected['com.android.adservices']])}"):
            select(ninja, "build.ninja", work)
        graph_file.write_text(contents + f"build {parent}/android_common_apex30/Other-unsigned.apk: make src\n")
        assert select(ninja, "build.ninja", work) == expected
        print(f"{len(APEXES)} APEX roots with validations and {len(APPS)} member paths selected; "
              f"{len(APPS)} unrelated candidates excluded")
        (work / "edges.tsv").write_text("".join(f"{a}\t{a}\t{expected[a]}\n" for a in APEXES)
                                        + "".join(f"{x}\t{k}\t{expected[k]}\n" for k, (_, x) in APPS.items()))
        app = "PermissionController"
        apk = work / expected[app]
        apk.parent.mkdir(parents=True)
        shutil.copyfile(args.own_unsigned_apk, apk)
        exports = work / "exports"
        exports.mkdir()
        sdk = work / workspace.SYSTEM_SDK
        sdk.parent.mkdir(parents=True)
        sdk.write_bytes(b"prebuilt system SDK")
        (work / workspace.PRUNED).write_text("packages/modules/Virtualization/microdroid\tpanic\n")
        with rejects("R8 library rules were not applied"):
            save(work, work, exports, app, expected[app])
        (work / workspace.R8_RECORD).write_text(r8_record)
        save(work, work, exports, app, expected[app])
        directory, = exports.glob("*/*/*")
        record = inspect(directory)
        assert record["module"] == app and record["soong_product"] == workspace.PRODUCT
        assert record["find_ignore"] == ["packages/modules/Virtualization/microdroid"]
        assert set(record["r8_library"]["jars"]) == set(workspace.R8_DEPS.values())
        (directory / "candidate.json").write_text(json.dumps(dict(record, r8_library=dict(record["r8_library"], jars={}))))
        with rejects("unexpected R8 library provenance"):
            inspect(directory)
        tampered = dict(record, soong_product="module_arm64")
        (directory / "candidate.json").write_text(json.dumps(tampered))
        with rejects("unexpected Soong product"):
            inspect(directory)
        (directory / "candidate.json").write_text(json.dumps(record))
        (directory / "candidate.apk").write_bytes(b"broken")
        try:
            inspect(directory)
        except ValueError:
            print("transport damage rejected")
        else:
            raise AssertionError("accepted damage")
        (directory / "candidate.apk").write_bytes(apk.read_bytes())
        check_apex_export(work, exports, expected)
        subprocess.run(["bash", "-n", Path(__file__).with_name("build.sh")], check=True)


if __name__ == "__main__":
    main()
