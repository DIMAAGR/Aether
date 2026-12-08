#!/usr/bin/env python3
"""Exercise selection against a saved r1 export and the original Android Ninja."""
import argparse
from pathlib import Path
import shutil
import subprocess
import tempfile
import xml.etree.ElementTree as ET

from export import inspect, revisions, save
from inputs import APPS, additions, select


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("old", type=Path)
    parser.add_argument("r1", type=Path)
    parser.add_argument("ninja", type=Path)
    parser.add_argument("own_unsigned_apk", type=Path)
    args = parser.parse_args()
    ninja = args.ninja.resolve()
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        extra = work / "additions.xml"
        names = additions(args.old, ET.parse(args.r1).getroot(), extra, [])
        assert len(names) == 16
        current = ET.parse(args.old)
        # Synthetic resolved revisions only for exercising the comparison.
        for project in ET.parse(extra).getroot():
            project.set("revision", "a" * 40)
            current.getroot().append(project)
        resolved = work / "resolved.xml"
        current.write(resolved)
        revisions(args.old, resolved, extra)
        original = current.getroot().find("project")
        original.set("revision", "0" * 40)
        current.write(work / "drift.xml")
        try:
            revisions(args.old, work / "drift.xml", extra)
        except ValueError:
            print("revision drift rejected")
        else:
            raise AssertionError("accepted drift")
        graph = ["rule make", "  command = touch $out"]
        apexes = {}
        expected = {}
        for app, (repo, apex) in APPS.items():
            parent = f"out/soong/.intermediates/{repo}/{app}"
            good = f"{parent}/android_common_apex30/{app}-unsigned.apk"
            other = f"{parent}/android_common/{app}-unsigned.apk"
            graph.extend([f"build {p}: make src" for p in (good, other)])
            apexes.setdefault(apex, []).append(good)
            expected[app] = good
        for apex, paths in apexes.items():
            graph.append(f"build {apex}: phony " + " ".join(paths))
        (work / "build.ninja").write_text("\n".join(graph) + "\n")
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
