#!/usr/bin/env python3
"""Exercise selection against a saved r1 export and the original Android Ninja."""
import argparse
from contextlib import contextmanager
from pathlib import Path
import shutil
import subprocess
import tempfile
import xml.etree.ElementTree as ET

from export import inspect, revisions, save
from inputs import APPS, additions, select
from car_sdk import CAR, CAR_REV, JAR, MARKER, MODULE, UI_AAR, prepare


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
        assert len(names) == 15 and CAR not in names
        current = ET.parse(args.old)
        # Synthetic resolved revisions only for exercising the comparison.
        for project in ET.parse(extra).getroot():
            project.set("revision", "a" * 40)
            current.getroot().append(project)
        resolved = work / "resolved.xml"
        current.write(resolved)
        revisions(args.old, resolved, extra)
        check_car(work, resolved, args.car_sdk_jar)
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
            good = f"{parent}/android_common_apex30/{app}-unsigned.apk"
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
        with rejects("Soong Error rule"):
            select(ninja, "build.ninja", work)
        graph_file.write_text(contents)
        assert select(ninja, "build.ninja", work) == expected
        print("4 APEX dependency paths selected; 4 unrelated candidates excluded")
        (work / "edges.tsv").write_text("".join(f"{k}\t{p}\n" for k, p in expected.items()))
        app = "PermissionController"
        apk = work / expected[app]
        apk.parent.mkdir(parents=True)
        shutil.copyfile(args.own_unsigned_apk, apk)
        exports = work / "exports"
        exports.mkdir()
        save(work, work, exports, app, expected[app])
        directory, = exports.glob("*/*/*")
        assert inspect(directory)["module"] == app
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
