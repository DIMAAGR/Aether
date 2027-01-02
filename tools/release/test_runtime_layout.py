import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from zipfile import ZipFile

import runtime


class RuntimeLayoutTests(unittest.TestCase):
    def restore_fixture(self, names, dest, data=b"profile"):
        root = dest.parent
        window = root / "window"
        window.write_bytes(b"view")
        (root / "aether-web.dylib").write_bytes(b"web")
        archive = root / (dest.name + ".zip")
        sha = runtime.digest(data)
        with ZipFile(archive, "x") as z:
            z.writestr(sha, data)
            z.writestr("index.json", json.dumps({name: [sha, False] for name in names}))
        pin = root / "pin"
        pin.write_text(runtime.checksum(archive))
        with patch.object(runtime, "PIN", pin):
            runtime.restore(archive, dest, window)

    def test_profile_layouts(self):
        sha = runtime.digest(b"profile")
        fixtures = {
            "m05-aosp-profile": ("aosp-profile", "product/system/framework/framework-res.apk"),
            "m05-window-manager/layer-profile": ("window-manager/layer-profile", "manifest.txt"),
            "m05-media": ("media", "libmedia_jni.so"),
            "m05-ndk": ("ndk", "libc.so"),
            "m07-modules": ("modules", "module.txt"),
            "android-runtime": ("runtime", "runtime.txt"),
            "store/apex": ("store/apex", "art.apex"),
            "store/sha256": ("store/sha256", sha),
        }
        expected = {f"essentials/android/{folder}/{leaf}" for folder, leaf in fixtures.values()}
        self.assertFalse(any(name.startswith("target/") for name in runtime.REQUIRED))
        for layout in ("old", "new"):
            with self.subTest(layout=layout), tempfile.TemporaryDirectory() as tmp:
                dest = Path(tmp) / "out"
                names = expected.union(runtime.REQUIRED)
                if layout == "old":
                    for old, (folder, _) in fixtures.items():
                        prefix = f"essentials/android/{folder}/"
                        names = {f"target/{old}/" + name.removeprefix(prefix)
                                 if name.startswith(prefix) else name for name in names}
                self.restore_fixture(names, dest)
                self.assertFalse((dest / "target").exists())
                self.assertEqual((dest / "host/aether-web.dylib").read_bytes(), b"web")
                for name in expected:
                    self.assertEqual((dest / name).read_bytes(), b"profile")
                    if "/store/" in name:
                        self.assertEqual((dest / name).stat().st_mode & 0o222, 0)

    def test_rejects_colliding_layouts_and_missing_manifest(self):
        manifest = "essentials/android/window-manager/layer-profile/manifest.txt"
        for extra in ({"target/m05-aosp-profile/a", "essentials/android/aosp-profile/b"},
                      {"target/m05-window-manager/layer-profile/manifest.txt"},
                      {"target/store/apex/a", "essentials/android/store/apex/b"}):
            with self.subTest(extra=extra), tempfile.TemporaryDirectory() as tmp:
                dest = Path(tmp) / "out"
                with self.assertRaisesRegex(ValueError, "collision"):
                    self.restore_fixture(extra.union(runtime.REQUIRED), dest)
                self.assertFalse((dest / "host/aether-window").exists())
        with tempfile.TemporaryDirectory() as tmp, self.assertRaisesRegex(ValueError, manifest):
            self.restore_fixture(set(runtime.REQUIRED) - {manifest}, Path(tmp) / "out")

    def test_rejects_wrong_store_object_name(self):
        for prefix in ("target/store", "essentials/android/store"):
            with self.subTest(prefix=prefix), tempfile.TemporaryDirectory() as tmp:
                name = prefix + "/sha256/" + "0" * 64
                with self.assertRaises(ValueError):
                    self.restore_fixture({name}.union(runtime.REQUIRED), Path(tmp) / "out")

    def test_index_preserves_empty_directories_and_rejects_duplicate_names(self):
        layer = "target/m05-window-manager/layer-profile"
        self.assertEqual(runtime.restored_entries([(layer, None)]),
                         {"essentials/android/window-manager/layer-profile": None})
        sibling = layer + "-other/flag"
        self.assertEqual(runtime.restored_entries([(sibling, None)]), {sibling: None})
        with self.assertRaisesRegex(ValueError, "collision"):
            json.loads('{"host/java/a": null, "host/java/a": null}',
                       object_pairs_hook=runtime.restored_entries)

    def test_restored_helpers_and_independent_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            src = root / "export"
            for name in runtime.REQUIRED:
                path = src / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"same object")
            (src / "host/java/bin/java").chmod(0o755)
            archive = root / "base.zip"
            runtime.freeze(src, archive)
            pin = root / "pin"
            pin.write_text(runtime.checksum(archive))
            window = root / "aether-window"
            window.write_bytes(b"view")
            with patch.object(runtime, "PIN", pin):
                with self.assertRaises(FileNotFoundError) as missing:
                    runtime.restore(archive, root / "no-web", window)
                self.assertEqual(Path(missing.exception.filename), root / "aether-web.dylib")
                (root / "aether-web.dylib").write_bytes(b"web")
                dest = root / "bundle"
                runtime.restore(archive, dest, window)
                java = dest / "host/java/bin/java"
                modules = dest / "host/java/lib/modules"
                self.assertFalse(java.samefile(modules))
                self.assertTrue(java.stat().st_mode & 0o111)
                self.assertFalse(modules.stat().st_mode & 0o111)
                with archive.open("ab") as altered:
                    altered.write(b"changed")
                with self.assertRaisesRegex(ValueError, "digest mismatch"):
                    runtime.restore(archive, root / "bad-pin", window)
                self.assertFalse((root / "bad-pin").exists())
