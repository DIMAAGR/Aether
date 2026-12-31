"""Exercise the header before rectangle decoding and the independent ashmem export."""
import textwrap
import unittest

from .linux_words import WORDS
from .selecao import ROOT, function, pilot


class GraphicBufferMagic(unittest.TestCase):
    def test_wire(self):
        src = ROOT / "src/subsystems"
        allocator = (src / "android/graphics_allocator.rs").read_text()
        ashmem = (src / "linux/ashmem.rs").read_text()
        draw = (src / "android/display/scene_wire/drawing.rs").read_text()
        declaration = "pub(crate) const GRAPHIC_BUFFER_MAGIC:"
        self.assertIn(declaration, allocator)
        magic = next(line for line in allocator.splitlines() if line.startswith(declaration))
        prefix = function(draw, "buffer_data").split("if let Some(size) = size {", 1)[1]
        prefix = prefix[:prefix.index("let [width, height, stride, format]")]
        export = function(textwrap.dedent(ashmem[ashmem.index("    pub(super) fn drawing("):
                                                ashmem.index("    pub(super) fn received_fonts(")]),
                          "drawing")
        self.assertIn("GRAPHIC_BUFFER_MAGIC", export)
        self.assertIn("GRAPHIC_BUFFER_MAGIC", prefix)
        pilot(WORDS + "mod android { pub mod graphics_allocator { " + magic + " } }" + r"""
use android::graphics_allocator::GRAPHIC_BUFFER_MAGIC;
use std::{io, sync::Arc};
type File = ();
struct Region { graphics: Option<[u8; 28]>, reader: Option<Arc<File>>, size: u64 }
impl Region {
    fn state(&self) -> &Self { self }
""" + export.replace("pub(super) ", "") + r"""
}
struct Reader<'a>(&'a [u32], usize);
impl Reader<'_> {
    fn position(&self) -> usize { self.1 * 4 }
    fn i32(&mut self) -> io::Result<i32> {
        let word = self.0[self.1];
        self.1 += 1;
        Ok(word as i32)
    }
}
fn unsupported() -> io::Error { io::ErrorKind::Unsupported.into() }
""" + function(draw, "expect").replace("pub(super) ", "") + r"""
fn header(r: &mut Reader<'_>) -> io::Result<()> {
""" + prefix + r"""
    Ok(())
}
fn main() {
    let mut words = [1u32, 80, 1, 0x4742_3031, 67, 13, 68, 1, 1, 0x933, 12, 23, 0, 1, 7, 0];
    let issued: [u8; 28] = [67u32, 13, 68, 1, 0x933, 5, 6].map(u32::to_le_bytes)
        .concat().try_into().unwrap();
    let region = Region { graphics: Some(issued), reader: Some(Arc::new(())), size: 3536 };
    for (word, valid) in [(0x4742_3031, true), (0x4742_3030, false), (0x3130_4247, false)] {
        words[3] = word;
        let mut r = Reader(&words, 0);
        assert_eq!(header(&mut r).is_ok(), valid);
        assert_eq!(r.position(), 16);
        let mut blob: Vec<_> = words[1..].iter().flat_map(|w| w.to_le_bytes()).collect();
        blob.extend_from_slice(&issued);
        assert_eq!(region.drawing(&blob).is_some(), valid);
    }
}
""")
