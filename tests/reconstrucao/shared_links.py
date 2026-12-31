"""AET-241. Exercise calls hidden by aliases, imports and match guards."""
import re
import unittest

from .linux_words import WORDS, socket_reader
from .selecao import ROOT, function, pilot
from .shared_hex import hex_module

SUBSYSTEMS = ROOT / "src/subsystems"
SOCKETS = SUBSYSTEMS / "linux/sockets"


class SharedLinks(unittest.TestCase):
    def test_remember(self):
        android = SUBSYSTEMS / "android"
        source = (android / "package/contents.rs").read_text()
        self.assertIn("use super::signature::{cache_dir, hex_digest};", source)
        admission = (android / "admission/mod.rs").read_text()
        self.assertRegex(admission, r"pub\(crate\) use digest::\{[^}]*\bhex,")
        exported = (android / "admission/digest.rs").read_text()
        self.assertIn("pub(crate) use crate::shared::algorithms::digest::{hex, hex_text};", exported)
        signature = (android / "package/signature/mod.rs").read_text()
        alias = "pub(super) use crate::subsystems::android::admission::hex as hex_digest;"
        self.assertIn(alias, signature.splitlines())
        # Observe contact with the cache, without touching a user's cache directory.
        pilot(hex_module() + """
mod subsystems { pub mod android { pub mod admission {
    pub(crate) use crate::shared::algorithms::digest::hex;
}}}
mod signature {
""" + alias + """
}
use signature::hex_digest;
use std::cell::Cell;
thread_local! { static CALLS: Cell<(u32,u32)> = const { Cell::new((0,0)) }; }
fn cache_dir(create:bool)->Option<()> {
    assert!(create);
    let (n,w)=CALLS.get(); CALLS.set((n+1,w)); Some(())
}
fn kept(_: &(), _: &str)->bool { false }
fn keep(_: &(), digest: &str) {
    assert_eq!(digest,"0a".repeat(32));
    let (n,w)=CALLS.get(); CALLS.set((n,w+1));
}
""" + function(source, "remember") + """
fn main() {
    for bad in ["a".repeat(63),"A".repeat(64),"g".repeat(64),"0".repeat(65)] {
        remember(&bad);
        assert_eq!(CALLS.get(),(0,0));
    }
    remember(&"0a".repeat(32));
    assert_eq!(CALLS.get(),(1,1));
}
""")

    def test_packet_offsets(self):
        source = (SOCKETS / "packets.rs").read_text()
        self.assertRegex(source, r"use super::\{[^}]*\bread_u64,")
        body = function(source, "message")
        fields = re.findall(r"read_u64\(&header, (\d+)\)", body)
        self.assertEqual(fields, ["0", "32", "40", "24", "16"])
        calls = re.findall(r"read_u64\(&header, \d+\)", body)
        # Decode an unaligned header. Python supplies the independent byte values.
        data = bytes(range(1, 57))
        expected = [int.from_bytes(data[i:i + 8], "little") for i in (0, 32, 40, 24, 16)]
        pilot(WORDS + socket_reader((SOCKETS / "mod.rs").read_text()) + """
fn main() {
    let storage: Vec<u8> = (0..=56).collect();
    let header = &storage[1..];
    assert_eq!([""" + ",".join(calls) + """], """ + str(expected) + """);
}
""")

    def test_rights_decode(self):
        source = (SOCKETS / "rights.rs").read_text()
        header = next(line for line in source.splitlines() if "const HEADER:" in line)
        decode = function(source, "decode")
        self.assertIn("super::read_u64(header, 0)", decode)
        pilot(WORDS + socket_reader((SOCKETS / "mod.rs").read_text())
              + "\nmod rights {\n" + header + "\n" + decode + """
}
fn main() {
    let mut data = [0u8; 24];
    data[0] = 20;
    data[8] = 1;
    data[12] = 1;
    data[16..20].copy_from_slice(&[4,3,2,1]);
    assert_eq!(rights::decode(&data),Some(vec![0x01020304]));
    assert_eq!(rights::decode(&data[..20]),Some(vec![0x01020304]));
    assert_eq!(rights::decode(&data[..19]),None);
    assert_eq!(rights::decode(&data[..15]),None);
    data[7] = 1;
    assert_eq!(rights::decode(&data),None);
}
""")

    def test_lifecycle_guard(self):
        source = (SUBSYSTEMS / "execution/elf/dynamic.rs").read_text()
        reader = "use crate::shared::codecs::binary::little_endian::u64_at;"
        self.assertIn(reader, source.splitlines())
        body = source.split("fn lifecycle_array(", 1)[1].split("\n    }\n", 1)[0]
        self.assertIn("slots.chunks_exact(8)", body)
        guard = re.search(r"None if (matches!\(u64_at\(raw, 0\), [^)]+\)) => continue,", body)
        self.assertIsNotNone(guard)
        # Only absent relocations with either sentinel may skip the slot.
        pilot(WORDS + reader + """
fn skip(raw: &[u8]) -> bool { """ + guard[1] + """ }
fn main() {
    assert!(skip(&[0;8]));
    assert!(skip(&[255;8]));
    for i in 0..8 {
        let mut slot=[0;8]; slot[i]=1;
        assert!(!skip(&slot));
        let mut slot=[255;8]; slot[i]=254;
        assert!(!skip(&slot));
    }
}
""")
