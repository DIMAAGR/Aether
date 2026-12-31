"""Run descriptor placement and volume selection on deterministic in-memory tables."""
import unittest

from .linux_memory import LINUX, method
from .selecao import pilot


DESCRIPTORS = LINUX / "descriptors"


class DescriptorPlacement(unittest.TestCase):
    def test_table(self):
        table = (DESCRIPTORS / "mod.rs").read_text()
        opening = (DESCRIPTORS / "opening.rs").read_text()
        constants = "\n".join(next(line for line in table.splitlines() if "const " + name + ":" in line)
                              for name in ("EMFILE", "O_LARGEFILE"))
        pilot(constants + r"""
use std::collections::BTreeMap;
const OPEN_FILES: i32 = 6;
type Content = u32;
#[derive(Clone, Debug, PartialEq)]
struct Descriptor { content: Content, name: Vec<u8>, offset: u64, cloexec: bool, status_flags: u32 }
struct Table { opened: BTreeMap<i32, Descriptor> }
impl Table {
""" + method(table, "next_fd") + method(table, "next_fd_from")
              + method(opening, "place") + method(opening, "place_transaction") + r"""
}
fn main() {
    let mut t = Table { opened: BTreeMap::new() };
    assert_eq!(t.place(81, |fd| format!("s:{fd}").into_bytes(), false, 7), Some(3));
    assert_eq!(t.opened[&3], Descriptor { content: 81, name: b"s:3".to_vec(),
                                         offset: 0, cloexec: false, status_flags: 7 });
    assert_eq!(t.place_transaction(82, b"a"), 4);
    assert_eq!(t.place_transaction(83, b"b"), 5);
    let before = t.opened.clone();
    assert_eq!(t.place(84, |_| panic!("a full table cannot name an entry"), true, 1), None);
    assert_eq!(t.place_transaction(84, b"c"), -24);
    assert_eq!(t.opened, before);
    t.opened.remove(&4);
    let mut path = *b"a\xff";
    assert_eq!(t.place_transaction(85, &path), 4);
    path.fill(0);
    assert_eq!(t.opened[&4], Descriptor { content: 85, name: b"a\xff".to_vec(),
                                         offset: 0, cloexec: true, status_flags: 0o400002 });
    assert_eq!(t.opened[&5], before[&5]);
}
""")

    def test_volume(self):
        volume = DESCRIPTORS / "volume"
        source = (volume / "opening.rs").read_text().replace("pub(in crate::subsystems::linux) ", "")
        root = next(line for line in (volume / "mod.rs").read_text().splitlines() if "const ROOT:" in line)
        pilot(root + r"""
#[derive(Debug, PartialEq)]
struct Pending(&'static str);
struct Volume { scope: Option<Vec<(Vec<u8>, ())>>, apk_reader: bool }
struct Table { shared: Option<Volume>, volume: Option<Volume> }
mod shared { pub fn resolve(path: &[u8]) -> Option<()> { (path==b"/public").then_some(()) } }
fn scoped(path: &[u8], prefix: &[u8]) -> Option<()> { path.starts_with(prefix).then_some(()) }
fn package_directory(path: &[u8]) -> bool { path == b"/data/pkg" }
impl Table {
    fn has_path(&self, path: &[u8]) -> bool { path == b"/data/grant" }
    fn private_child(&self, path: &[u8]) -> Option<()> { (path == b"/data/private").then_some(()) }
""" + method(source, "volume_at") + method(source, "on_volume") + r"""
}
fn main() {
    let mut t = Table { shared: None, volume: None };
    assert_eq!(t.on_volume(b"/data/pkg"), Ok(false));
    t.volume = Some(Volume { scope: None, apk_reader: false });
    assert_eq!(t.on_volume(b"/data/pkg"), Ok(true));
    for path in [b"/public".as_slice(), b"/data/grant", b"/data/private", b"/data/x\0"] {
        assert_eq!(t.on_volume(path), Ok(false));
    }
    assert_eq!(t.on_volume(b"/data/../file"), Err(Pending("caminho com .. no volume de dados")));
    t.shared = t.volume.take();
    assert_eq!(t.on_volume(b"/public"), Ok(true));
    t.volume = Some(Volume { scope: Some(vec![(b"/data/pkg/".to_vec(), ())]), apk_reader: true });
    assert_eq!(t.on_volume(b"/data/other/base.apk"), Ok(false));
    assert_eq!(t.on_volume(b"/data/pkg/other.apk"), Ok(false));
    assert_eq!(t.on_volume(b"/data/pkg/base.apk"), Ok(true));
}
""")
