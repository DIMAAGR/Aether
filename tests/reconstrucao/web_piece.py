"""Read complete and partial page messages against an independent byte layout."""
import unittest

from .linux_words import WORDS
from .selecao import ROOT, pilot


class WebPiece(unittest.TestCase):
    def test_wire(self):
        source = (ROOT / "src/subsystems/android/web/mod.rs").read_text()
        self.assertIn("little_endian::u32_at", source)
        limits = source[source.index("const FROM_PAGE:"):source.index("const BACKLOG:")]
        piece = source[source.index("#[derive(Debug, PartialEq, Eq)]"):source.index("/// The end of the channel")]
        pilot(WORDS + "use std::io;\n" + limits + piece + r"""
fn frame(kind: u32, more: u32, length: u32) -> Vec<u8> {
    [kind, 0x80654321, 0xff987654, more, length].map(u32::to_le_bytes).concat()
}
fn refused(bytes: &[u8]) {
    assert_eq!(Piece::decode(bytes).unwrap_err().kind(), io::ErrorKind::InvalidData);
}
fn main() {
    let mut bytes = vec![0xaa];
    bytes.extend(frame(64, 1, 2));
    bytes.extend([0xc3, 0xa9]);
    bytes.extend(frame(77, 0, 0));
    for end in 0..22 {
        assert_eq!(Piece::decode(&bytes[1..1 + end]).unwrap(), None);
    }
    let (piece, used) = Piece::decode(&bytes[1..]).unwrap().unwrap();
    assert_eq!(piece, Piece { kind: 64, page: 0x80654321, request: 0xff987654,
                              more: true, text: "é".into() });
    assert_eq!(used, 22);
    assert_eq!(Piece::decode(&bytes[1 + used..]).unwrap().unwrap().1, 20);
    for kind in [63, 75, 78] { refused(&frame(kind, 0, 1)); }
    refused(&frame(64, 2, 1));
    refused(&frame(64, 0, 240_001));
    let mut invalid = frame(64, 0, 1);
    invalid.push(0xff);
    refused(&invalid);
    let mut maximum = frame(64, 0, 240_000);
    maximum.resize(240_020, b'x');
    assert_eq!(Piece::decode(&maximum).unwrap().unwrap().1, 240_020);
}
""")
