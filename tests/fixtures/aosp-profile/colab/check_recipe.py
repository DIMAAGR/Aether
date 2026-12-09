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

from export import inspect, revisions, save
from inputs import APPS, CLOSURE, additions, select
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
        check_closure(work)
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
                 "build unrelated: g.android.Error", f"build car_header: make {MODULE}/{JAR} {UI_AAR}"]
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
            graph.append(f"build {apex}: phony " + " ".join(paths))
        graph_file = work / "build.ninja"
        contents = "\n".join(graph) + "\n"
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
        with rejects("PermissionController, ExtServices-tplus, SdkSandbox, SafetyCenterResources: Soong Error rule"):
            select(ninja, "build.ninja", work)
        graph_file.write_text(contents + f"build {parent}/android_common_apex30/Other-unsigned.apk: make src\n")
        assert select(ninja, "build.ninja", work) == expected
        print("4 APEX dependency paths selected; 4 unrelated candidates excluded")
        (work / "edges.tsv").write_text("".join(f"{k}\t{p}\n" for k, p in expected.items()))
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
        save(work, work, exports, app, expected[app])
        directory, = exports.glob("*/*/*")
        record = inspect(directory)
        assert record["module"] == app and record["soong_product"] == workspace.PRODUCT
        assert record["find_ignore"] == ["packages/modules/Virtualization/microdroid"]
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
        subprocess.run(["bash", "-n", Path(__file__).with_name("build.sh")], check=True)


if __name__ == "__main__":
    main()
