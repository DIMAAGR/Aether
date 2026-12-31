"""Exercise the production APK reader with a small sentinel boundary."""
import unittest

from .selecao import PACKAGE, ROOT, function, pilot


class ApkPrefix(unittest.TestCase):
    def test_read_boundary(self):
        source = (PACKAGE / "inspection/file.rs").read_text()
        pilot(r"""
use std::io::{self, Read, Cursor, ErrorKind};
const MAX_APK_SIZE: u64 = 8;
""" + function(source, "read_apk_prefix") + r"""
struct Short<'a>(&'a mut Cursor<Vec<u8>>, bool);
impl Read for Short<'_> {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        if self.1 {
            self.1 = false;
            return Err(ErrorKind::Interrupted.into());
        }
        let n = dst.len().min(2);
        self.0.read(&mut dst[..n])
    }
}
struct Failing;
impl Read for Failing {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(ErrorKind::PermissionDenied.into())
    }
}
fn main() {
    for len in [0, 1, 7, 8, 9, 16] {
        for capacity in [0, 8] {
            let mut input = Cursor::new((0..=len).collect::<Vec<u8>>());
            input.set_position(1);
            let bytes = read_apk_prefix(Short(&mut input, true), capacity).unwrap();
            assert_eq!(bytes, (1..=len.min(9)).collect::<Vec<u8>>());
            assert_eq!(input.position(), 1 + u64::from(len.min(9)));
            assert!(bytes.capacity() >= capacity);
        }
    }
    let input = Cursor::new([1, 2]).chain(Failing);
    assert_eq!(read_apk_prefix(input, 0).unwrap_err().kind(), ErrorKind::PermissionDenied);
}
""")

    def test_consumer_order(self):
        for path, method, calls in [
            (PACKAGE / "inspection/file.rs", "read_stream",
             ["read_apk_prefix(", "ApkError::read", "check_apk_size("]),
            (PACKAGE / "signature/verifier.rs", "verify_file_with_digest",
             ["read_cached(", "try_clone()", "len > MAX_APK_SIZE", "reader.seek(",
              "read_apk_prefix(", "verify_snapshot_cached("]),
            (ROOT / "src/core/app/activity/visual/update.rs", "installed",
             ["installed_file(", "read_apk_prefix(", "sha256_hex(", "verified_package(",
              "split_profile("]),
        ]:
            with self.subTest(method=method):
                body = function(path.read_text(), method)
                self.assertEqual(body.count("read_apk_prefix("), 1)
                positions = [body.index(call) for call in calls]
                self.assertEqual(positions, sorted(positions))
