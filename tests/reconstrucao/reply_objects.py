"""Isolated Binder replies with each object channel and their combinations."""
import unittest
from textwrap import dedent

from .constant_modules import pilot
from .launch_wire import BINDER, reply_method, source
from .selecao import function


def status_method():
    methods = (BINDER / "host_service/registration.rs").read_text()
    start = methods.index("    pub(super) fn void_status")
    return function(dedent(methods[start:methods.index("\n    }", start) + 6]),
                    "void_status").replace("pub(super) ", "")


class ReplyObjects(unittest.TestCase):
    def test_status(self):
        _, head = source()
        pilot(head + r"""
struct Parcel {
    bytes: Vec<u8>, offsets: Vec<u64>, file: Option<()>, region: Option<()>, tube: Option<()>
}
impl Parcel {
""" + reply_method() + "\n}" + status_method() + r"""
fn main() {
    for mask in 0..16 {
        let mut reply = Parcel {
            bytes: vec![0; 4], offsets: if mask & 1 != 0 { vec![0] } else { vec![] },
            file: (mask & 2 != 0).then_some(()), region: (mask & 4 != 0).then_some(()),
            tube: (mask & 8 != 0).then_some(()),
        };
        if mask == 0 { void_status(&reply).unwrap(); }
        else { assert_eq!(void_status(&reply).unwrap_err().kind(), ErrorKind::InvalidData); }
        for (status, error) in [(-5i32, ErrorKind::ResourceBusy), (-1, ErrorKind::PermissionDenied)] {
            reply.bytes = status.to_le_bytes().to_vec();
            assert_eq!(void_status(&reply).unwrap_err().kind(),
                if mask == 0 { error } else { ErrorKind::InvalidData });
        }
        reply.bytes = vec![0; 5];
        assert_eq!(void_status(&reply).unwrap_err().kind(), ErrorKind::InvalidData);
    }
}
""")

    def test_routes(self):
        self.assertIn("reply.has_reply_objects()", status_method())
        call = function(source()[0], "call")
        self.assertLess(call.index("free_buffer(SLOT)?"), call.index("reply.has_reply_objects()"))
