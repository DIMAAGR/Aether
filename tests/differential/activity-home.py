"""Check the HOME process projection against a completed four-module session."""
import hashlib
import runpy
import sys
import tempfile
from pathlib import Path

here = Path(__file__).resolve().parent
domain = runpy.run_path(str(here / "binder-domain.py"))
project = domain["project_ui_boot_jars"]
session = Path(sys.argv[1]) / "session"
roles = {"AETHER_TEST_ROLE_APEX": str(session.parent / "role-apex.tsv"),
         "AETHER_TEST_TETHERING_APEX": "1"}
if not __debug__:
    raise RuntimeError("assertions required")

with tempfile.TemporaryDirectory(dir=domain["ROOT"] / "target") as folder:
    root = Path(folder)
    child = root / "child"
    child.mkdir()
    project(session, child, roles)
    manifest = child / "manifest.txt"
    entries = manifest.read_text().splitlines()
    assert len(entries) == 14 and len(list(child.rglob("*.jar"))) == 7
    for row in entries:
        kind, path, *rest = row.split()
        if kind == "file":
            assert "/javalib/framework-" in path and rest[1:] == ["1000", "1000", "0644"]
            assert hashlib.sha256((child / path[1:]).read_bytes()).hexdigest() == rest[0]
    print("verified seven framework JARs, owners, permissions and mounts")
    for variant, rows in (
        ("missing", entries[1:]),
        ("duplicate", entries + [entries[0]]),
        ("permissions", [row.replace(" 0644", " 0666") for row in entries]),
        ("tampered", entries),
    ):
        manifest.write_text("\n".join(rows))
        if variant == "tampered":
            file = next(child.rglob("*.jar"))
            file.unlink()
            file.write_bytes(b"changed")
        try:
            project(child, root / variant, roles)
        except RuntimeError as error:
            print(variant, error)
        else:
            raise AssertionError(variant)
        assert not (root / variant).exists()

    icu = domain["project_icu_directory"]
    name = "apex/com.android.i18n/etc/icu/icudt75l.dat"
    file = root / name
    file.parent.mkdir(parents=True)
    for variant in ("missing", "symlink"):
        if variant == "symlink":
            file.symlink_to((session / name).resolve())
        try:
            icu(root)
        except RuntimeError as error:
            print(variant, error)
        else:
            raise AssertionError(variant)
        assert not (root / "manifest.txt").exists()
    file.unlink()
    domain["ARTIFACTS"]["clone"](session / name, file, allow_copy=False)
    icu(root)
    assert (root / "manifest.txt").read_text() == "dir /apex/com.android.i18n/etc/icu 0 2000\n"
    print("verified ICU directory projection")

    config = domain["project_ui_config"]
    path = "dev/__properties__/u:object_r:config_prop:s0"
    for folder in ("ui", "invalid", "denied"):
        (root / folder / path).parent.mkdir(parents=True)
    config(session, root / "ui")
    assert (root / "ui" / path).stat().st_ino != (session / path).stat().st_ino
    digest = hashlib.sha256((session / path).read_bytes()).hexdigest()
    assert (root / "ui/manifest.txt").read_text() == f"file /{path} {digest} 0 0\n"
    domain["ARTIFACTS"]["clone"](session / path, root / "invalid" / path, allow_copy=False)
    with (root / "invalid" / path).open("r+b") as stream:
        stream.seek(-1, 2)
        stream.write(b"x")
    try:
        config(root / "invalid", root / "denied")
    except RuntimeError as error:
        assert "unexpected headless" in str(error)
    else:
        raise AssertionError("modified config_prop accepted")
    assert not (root / "denied/manifest.txt").exists()
    print("verified headless config_prop grant and rejected modified area")
