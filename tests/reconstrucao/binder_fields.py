"""Check the fixed Binder fields and every incomplete prefix before dispatch."""
import re
import unittest

from .linux_words import WORDS
from .selecao import ROOT, pilot


WIRE = ROOT / "src/subsystems/android/binder/context_transport"


class BinderFields(unittest.TestCase):
    def test_frames(self):
        # Endpoint and client headers are different, even when both contain a node.
        layouts = {
            "client": [
                ("NODE_WORK {", "bytes", 18, [(64, 2), (64, 10)]),
                ("!matches!(kind, 8 | 9)", "metadata", 32,
                 [(64, 0), (64, 8), (32, 16), (32, 20), (32, 24), (32, 28)]),
                ("fn node_counts(", "data", 8, [(32, 0), (32, 4)]),
            ],
            "endpoint": [
                ("INSTALL =>", "data", 20, [(32, 0), (64, 4), (64, 12)]),
                ("CALL | REPLY =>", "numbers", 12, [(32, 0), (32, 4), (32, 8)]),
                ("ACK_NODE =>", "bytes", 17, [(64, 1), (64, 9)]),
                ("RETIRE_NODE =>", "data", 9, [(64, 1)]),
                ("CHANGE_REFERENCE =>", "data", 5, [(32, 1)]),
                ("DEATH_WATCH =>", "data", 13, [(32, 1), (64, 5)]),
            ],
        }
        fragments = []
        for module, frames in layouts.items():
            source = (WIRE / f"{module}.rs").read_text()
            for marker, name, size, fields in frames:
                block = source.split(marker, 1)[1]
                read = re.search(rf"let mut {name} = \[0; {size}\];\s*channel\.read_exact\(&mut {name}\)\?;", block)
                self.assertIsNotNone(read, marker)
                raw = bytes(range(128, 128 + size))
                assertions = []
                for width, at in fields:
                    expr = f"u{width}_at(&{name}, {at})"
                    self.assertIn(expr, block[read.end():read.end() + 640], marker)
                    value = int.from_bytes(raw[at:at + width // 8], "little")
                    assertions.append(f"assert_eq!({expr}, {value}u{width});")
                fragments.append(f"""
{{
    let bytes: [u8; {size}] = {list(raw)};
    fn decode(mut channel: &[u8]) -> std::io::Result<()> {{
        {read.group()}
        {' '.join(assertions)}
        Ok(())
    }}
    for n in 0..bytes.len() {{
        assert_eq!(decode(&bytes[..n]).unwrap_err().kind(), std::io::ErrorKind::UnexpectedEof);
    }}
    decode(&bytes).unwrap();
}}
""")
        pilot(WORDS + "use std::io::Read;\nuse shared::codecs::binary::little_endian::{u32_at,u64_at};\n"
              + "fn main() {\n" + "\n".join(fragments) + "\n}")

    def test_bridge(self):
        from .binder_bridge import wire

        # Real frame reader, including a second frame after a short-read source.
        wire(r"""
let bytes=expected();
for cut in 0..22 {
    let (s,mut peer)=pair(3);
    peer.write_all(&bytes[..cut]).unwrap(); drop(peer);
    assert_eq!(Frame::read(&s).err().unwrap().kind(),ErrorKind::UnexpectedEof);
}
let (s,mut peer)=pair(3);
peer.write_all(&bytes).unwrap(); peer.write_all(&[0;22]).unwrap(); drop(peer);
let frame=Frame::read(&s).unwrap();
assert_eq!((frame.target,frame.code,frame.flags),(0x01020304,7,3));
assert_eq!((frame.bytes.len(),frame.offsets.len()),(1536,64));
assert_eq!(frame.offsets[63],63*24);
assert_eq!(Frame::read(&s).unwrap().kind,0);
assert_eq!(MARK.load(Relaxed),1);
let mut bytes=[0;25];
assert_eq!(object(&mut bytes,1).unwrap().len(),24);
for offset in [2,u64::MAX] {
    assert_eq!(object(&mut bytes,offset).unwrap_err().kind(),ErrorKind::InvalidData);
}
""")
        outgoing = (WIRE.parent / "bridge/outgoing.rs").read_text()
        self.assertEqual(outgoing.count("u64_at(object, 8)"), 2)
        self.assertEqual(outgoing.count("u32_at(object, 0)"), 2)
        self.assertIn("u32_at(object, 4)", outgoing)
        self.assertIn("u32_at(&head, at)", (WIRE.parent / "bridge/wire.rs").read_text())

    def test_rights(self):
        from .constant_modules import pilot as constants_pilot
        from .health_callback import transfer

        source = transfer()
        constants_pilot(WORDS + "use std::io;\n" + source + r"""
fn main() {
    let mut p=Payload{bytes:vec![0;28],offsets:vec![4],..Default::default()};
    p.bytes[4..8].copy_from_slice(&TYPE_FD.to_le_bytes());
    assert_eq!(p.file_offset().unwrap(),Some(4));
    for offset in [1,8,u64::MAX-3] {
        p.offsets[0]=offset;
        assert_eq!(p.file_offset().unwrap_err().kind(),io::ErrorKind::InvalidInput);
    }
    p.offsets=vec![4,4];
    assert_eq!(p.file_offset().unwrap_err().kind(),io::ErrorKind::InvalidInput);
    p.offsets=vec![4];
    p.bytes[4..8].copy_from_slice(&TYPE_BINDER.to_le_bytes());
    p.bytes[8..12].copy_from_slice(&0x80000001u32.to_le_bytes());
    p.bytes[12..20].copy_from_slice(&0x1234567811223344u64.to_le_bytes());
    p.bytes[20..].copy_from_slice(&0xfedcba9876543210u64.to_le_bytes());
    let own=Arc::new(Endpoint::default());
    let before=p.bytes.clone();
    p.transfer(&own,3,&own,|file| {assert!(!file);Ok(true)}).unwrap();
    assert_eq!(p.bytes,before);
    assert_eq!(p.references.len(),1);
    p.bytes.pop();
    assert_eq!(p.file_offset().unwrap_err().kind(),io::ErrorKind::InvalidInput);
}
""")
        for field in ("u32_at(data, 0)", "u32_at(data, at)", "u64_at(data, at)"):
            self.assertIn(field, source)

    def test_policy(self):
        from .constant_modules import pilot as constants_pilot
        from .unix_retire import host

        source = WIRE.parent / "policy/mod.rs"
        constants_pilot(WORDS + host() + f'#[path="{source}"] mod policy;\n' + r"""
mod android {pub mod admission {
    #[derive(Clone,Copy)] pub struct AdmittedApp;
    impl AdmittedApp {pub fn package(self)->&'static str{"example.app"}}
}}
use std::{io::{ErrorKind,Write},os::unix::net::UnixStream,net::Shutdown};
fn main(){
    let bytes:Vec<_>=(0..24).collect();
    for cut in 0..=24 {
        let (own,mut peer)=UnixStream::pair().unwrap();
        let mut p=policy::Policy::new(own).unwrap();
        peer.write_all(&[3]).unwrap();
        peer.write_all(&bytes[..cut]).unwrap();
        peer.shutdown(Shutdown::Write).unwrap();
        let result=p.access_vector("read");
        if cut==24 {
            assert_eq!(result.unwrap(),Some([0x03020100,0x07060504,0x0b0a0908,
                0x0f0e0d0c,0x13121110,0x17161514]));
        } else {
            assert_eq!(result.unwrap_err().kind(),ErrorKind::UnexpectedEof);
            assert_eq!(p.access_vector("again").unwrap_err().kind(),ErrorKind::NotConnected);
        }
    }
}
""")
        self.assertIn("u32_at(&payload,", (source.parent / "access.rs").read_text())
