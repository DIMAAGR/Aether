"""AET-251. Verify both migration snapshots without reading the Git index or running guests."""
import hashlib
import os
from pathlib import Path
import unittest


ROOT = Path(os.environ.get("AETHER_DESCRIPTOR_COPY", Path(__file__).resolve().parents[2]))
BASE = ROOT / "src/subsystems/linux/descriptors"
SOURCES = {
    # Hash of three unchanged areas (flags, open_inner and tests) -> complete original.
    "1f790fcf56eb870d67353ea8e3a59259cc4724f7facc13593336237d48c14772":
        "2507fb121fc99bca70bb136437cbfc67e086571fa7d01239463d65948ecaf171",
    "bdad01e772713f3cdae4cb4f7a0532f60295fbc657597e06f412e1b158e7826f":
        "6ec22b48b5c3e3bb2bbbf9d837d56740087e5489f4df05a13f50f8c0913854d6",
}


def text(name):
    return (BASE / (name + ".rs")).read_bytes().decode()


def variant(parent):
    protected = (parent[parent.index("const EMFILE:"):parent.index("const O_CLOEXEC:")]
                 + parent[parent.index("    fn open_inner("):parent.index("    fn next_fd(")]
                 + parent[parent.index("#[cfg(test)]\nmod tests"):])
    return hashlib.sha256(protected.encode()).hexdigest()


class DescriptorOwners(unittest.TestCase):
    def assert_leaf(self, name, methods):
        parent = text("mod")
        self.assertEqual(parent.count(f"\nmod {name};\n"), 1)
        child = text(name)
        self.assertNotIn("#[test]", child)
        self.assertNotIn("pub(crate)", child)
        self.assertNotIn("\n    pub fn ", child)
        for method in methods.split():
            self.assertEqual(child.count(f"pub(in super::super) fn {method}("), 1, method)
            self.assertNotIn(f"fn {method}(", parent)

    def test_opening(self):
        self.assert_leaf("opening", "open open_proc open_uevent publish_transferred publish_document publish_pipe")
        src = text("opening")
        self.assertLess(src.index("self.admits_binder_path(path)"), src.index("self.open_binder(path, flags)"))
        self.assertIn("self.open_inner(path, flags, device)", src)

    def test_io(self):
        self.assert_leaf("io", "private_reader shareable writable_document resolve_io mapping_source seek read")
        self.assertIn("Self::io_file(file, entry.status_flags)", text("io"))

    def test_status(self):
        self.assert_leaf("status", "pollable directory_child resource set_fd_flags set_status_flags fcntl unlink close")
        self.assertIn("self.unlink(number)", text("status"))

    def test_variants(self):
        parent = text("mod")
        self.assertIn(variant(parent), SOURCES)
        for name in ("opening", "io", "status"):
            self.assertIn(f"\nmod {name};", parent)
            leaf = text(name)
            self.assertNotIn("O_NOCTTY", leaf)
            self.assertNotIn("fn open_inner(", leaf)

    def test_coverage(self):
        # Migration receipt: restore each original byte without Git, including
        # comments between methods and the particular variant's inline tests.
        parent = text("mod")
        declarations = "mod io;\nmod opening;\nmod status;\n"
        self.assertEqual(parent.count(declarations), 1)
        front = parent.replace(declarations, "")
        # Interleave contiguous groups using independent source anchors.
        sections = [
            ("mod", "//! Descritores"),
            ("opening", "    // r1 libhardware_legacy"),
            ("mod", "    fn notify_file("),
            ("opening", "    pub(super) fn publish_timer("),
            ("status", "    pub(super) fn nonblocking("),
            ("opening", "    pub(super) fn grant_shared_memory("),
            ("mod", "    fn open_inner("),
            ("opening", "    pub(super) fn publish_unix_stream("),
            ("io", "    /// A regular file of the app's own data"),
            ("opening", "    /// The other side of "),
            ("io", "    /// Whether "),
            ("opening", "    pub(super) fn publish_pipe("),
            ("io", "    pub(super) fn pipe_end("),
            ("status", "    /// A regular file or a directory,"),
            ("io", "    pub(super) fn materialize("),
            ("status", "    pub(super) fn set_fd_flags("),
            ("io", "    pub(super) fn available("),
            ("mod", "}\n\n#[cfg(test)]\nmod tests"),
        ]
        sources = {"mod": front}
        for name in ("io", "opening", "status"):
            header, body = text(name).split("\nimpl Descriptors {\n")
            self.assertEqual(header.splitlines()[1:], ["use super::*;"])
            if name == "io":
                key = "crate::core::contracts::activation_trace_key()"
                self.assertEqual(body.count(key), 1)
                body = body.replace(key, '"AETHER_TEST_ACTIVATION_TRACE"')
            self.assertTrue(body.endswith("\n}\n"))
            sources[name] = body[:-2].replace("pub(in super::super)", "pub(super)").replace(
                "super::super::", "super::")
        pieces = []
        for i, (owner, anchor) in enumerate(sections):
            src = sources[owner]
            self.assertTrue(src.startswith(anchor), anchor)
            stop = next((src.index(other) for k, other in sections[i+1:] if k == owner), len(src))
            pieces.append(src[:stop].rstrip("\n"))
            sources[owner] = src[stop:]
        self.assertFalse(any(sources.values()))
        original = "\n\n".join(pieces[:-1]) + "\n" + pieces[-1] + "\n"
        self.assertEqual(hashlib.sha256(original.encode()).hexdigest(), SOURCES[variant(parent)])
