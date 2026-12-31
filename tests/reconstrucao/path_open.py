"""Keep path-based read opens separate from directory-relative operations."""
import os
import re
import unittest

from .selecao import ROOT, function

OWNER = ROOT / "src/platforms/macos/private_files/path.rs"
NAME = "open_read_nofollow_nonblock"
CONSUMERS = {
    "core/app/apk_input.rs": ["diagnostic_digest"],
    "core/app/activity/catalog.rs": ["installation"],
    "core/app/activity/system_fonts.rs": ["share"],
    "core/app/activity/binder_domain/grants.rs": ["directory_boot"],
    "core/app/activity/binder_domain/mod.rs": ["log_reader"],
    "core/app/activity/binder_domain/direct/angle.rs": ["acquire"],
    "core/app/activity/visual/selection.rs": ["read_bounded"],
    "core/app/activity/diagnostics/mod.rs": ["checked_stream"],
    "core/app/worker/artifact.rs": ["open_unread","open_with"],
    "subsystems/execution/runner/input.rs": ["read_provider"],
    "subsystems/android/properties/persistent.rs": ["open"],
    "subsystems/android/package/signature/verifier.rs": ["verifier","diagnose_file"],
}


def path_reader():
    """Supply the production helper to a standalone Rust pilot."""
    return (f"mod platforms {{pub mod private_files {{use std::{{fs::File,io}};"
            f"mod libc {{pub const O_NOFOLLOW:i32={os.O_NOFOLLOW};"
            f"pub const O_NONBLOCK:i32={os.O_NONBLOCK};}}\n"
            + function(OWNER.read_text(), NAME) + "\n}}\n")


def directory_reader():
    """Production function only. Enclosing module provides File, io and libc."""
    return function(OWNER.read_text(), "open_directory_nofollow")


class PathOpen(unittest.TestCase):
    def test_directory_routes(self):
        activity = ROOT / "src/core/app/activity"
        cache = (activity / "package_cache/mod.rs").read_text()
        self.assertIsNone(re.search(r"\bfn\s+directory\s*\(", cache))
        for path in (ROOT / "src/core").rglob("*.rs"):
            with self.subTest(path=path):
                self.assertIsNone(re.search(r"\bpackage_cache::directory\b", path.read_text()))
        for path, names in [
            (activity / "snapshot.rs", ("create",)),
            (activity / "diagnostics/retention.rs", ("cleanup", "new")),
            (activity / "visual/container/location.rs", ("locate",)),
            (ROOT / "src/subsystems/android/package/signature/verifier.rs", ("verifier",)),
            (ROOT / "src/platforms/macos/app_launcher.rs", ("folder", "publish")),
        ]:
            source = path.read_text()
            for name in names:
                with self.subTest(path=path, name=name):
                    match = re.search(
                        rf"^([ \t]*)(?:pub(?:\([^)]*\))? )?fn {name}\b(.*?)^\1}}",
                        source, re.M | re.S,
                    )
                    self.assertIsNotNone(match)
                    body = match[2]
                    self.assertIn("open_directory_nofollow(", body)
                    self.assertNotIn("libc::O_DIRECTORY", body)
        self.assertRegex(directory_reader(), r"\.read\(true\)")

    def test_routes(self):
        duplicated = re.compile(
            r"(?:File::options|OpenOptions::new)\(\)\s*\.read\(true\)\s*"
            r"\.custom_flags\(libc::O_NOFOLLOW \| libc::O_NONBLOCK\)"
        )
        for path, names in CONSUMERS.items():
            source = (ROOT / "src" / path).read_text()
            with self.subTest(path=path):
                self.assertIsNone(duplicated.search(source))
                for name in names:
                    methods = re.findall(
                        rf"^([ \t]*)(?:pub(?:\([^)]*\))? )?fn {name}\b(.*?)^\1}}",
                        source, re.M | re.S,
                    )
                    call = "crate::platforms::private_files::" + NAME + "("
                    self.assertEqual(sum(body.count(call) for _, body in methods), 1, name)
