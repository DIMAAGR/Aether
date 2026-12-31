"""Read bounded fields after validation; retain the Android wire and naming rules."""
import unittest

from .linux_words import WORDS
from .selecao import ROOT, function, pilot


NETD = ROOT / "src/subsystems/android/netd"


class NetdFields(unittest.TestCase):
    def test_control(self):
        source = (NETD / "control.rs").read_text()
        start = source.rindex("#[derive", 0, source.index("pub(crate) enum Request"))
        end = source.index("\n}", source.index("pub(crate) fn decode(")) + 2
        request = source[start:end]
        self.assertIn("u64_at(&bytes, 1)", request)
        self.assertIn("u32_at(&bytes, 9)", request)
        self.assertIn("u32_at(&bytes, 13)", request)
        self.assertEqual(request.count("u64_at(&bytes, 9)"), 2)
        pilot(WORDS + "use std::io;\n" + request + r"""
fn main() {
    let generation = 0x8877665544332211_u64;
    let cookie = 0xfedcba9888abcdef_u64;
    let mut bytes = [0; 17];
    bytes[1..9].copy_from_slice(&generation.to_le_bytes());
    bytes[9..].copy_from_slice(&cookie.to_le_bytes());
    for (op, expected) in [
        (11, Request::SetOwner(generation, 0x88abcdef, 0xfedcba98)),
        (18, Request::NextCookie(generation, cookie)),
        (19, Request::CookieTag(generation, cookie)),
    ] {
        bytes[0] = op;
        assert_eq!(Request::decode(bytes).unwrap(), expected);
        assert_eq!(expected.encode(), bytes);
    }
    for op in [0, 1, 2, 5, 16, 255] {
        bytes[0] = op;
        assert_eq!(Request::decode(bytes).unwrap_err().kind(), io::ErrorKind::InvalidInput);
    }
    bytes[0] = 16;
    bytes[13..].copy_from_slice(&255u32.to_le_bytes());
    assert_eq!(Request::decode(bytes).unwrap(), Request::SetPermission(generation, 0x88abcdef, 255));
    bytes[1..9].fill(0);
    assert_eq!(Request::decode(bytes).unwrap_err().kind(), io::ErrorKind::InvalidInput);
}
""")

    def test_name(self):
        source = (NETD / "certificates.rs").read_text()
        named = function(source, "named")
        self.assertIn("little_endian::u32_at", named)
        pilot(WORDS + r"""
use std::{collections::BTreeMap, io};
const BEGIN:&str = "<";
const END:&str = ">";
fn decode(value:&str)->Option<Vec<u8>> { Some(value.as_bytes().to_vec()) }
fn subject(bytes:&[u8])->Option<&[u8]> { Some(bytes) }
mod legacy_digest {
    pub fn md5(bytes:&[u8])->std::io::Result<[u8;16]> {
        if bytes == b"fail" { return Err(std::io::ErrorKind::Other.into()); }
        let mut out = [0xee;16];
        out[..4].copy_from_slice(&[0x78,0x56,0x34,0x02]);
        Ok(out)
    }
}
""" + named + r"""
fn main() {
    assert_eq!(named("<one><two>").unwrap(),
               [("02345678.0".into(), "<one>\n".into()), ("02345678.1".into(), "<two>\n".into())]);
    assert_eq!(named("<one><bad").unwrap_err().kind(), io::ErrorKind::InvalidData);
    assert_eq!(named("<fail>").unwrap_err().kind(), io::ErrorKind::Other);
}
""")
