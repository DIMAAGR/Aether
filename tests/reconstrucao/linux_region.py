"""Exercise the real ashmem region setters without a guest or shared mapping."""
import textwrap
import unittest

from .selecao import ROOT, function, pilot


class LinuxRegion(unittest.TestCase):
    def test_reuse_name_until_mapping(self):
        source = (ROOT / "src/subsystems/linux/ashmem.rs").read_text()
        start = source.index("    fn state(")
        body = textwrap.dedent(source[start:source.index("\n}", start)])
        pilot(r"""
use std::sync::Mutex;
const EINVAL: i64 = 22;
struct State { memory: Option<()>, name: Vec<u8> }
struct Region(Mutex<State>);
impl Region {
""" + function(body, "state") + "\n" + function(body, "set_name") + r"""
}
fn main() {
    let region = Region(Mutex::new(State { memory: None, name: Vec::new() }));
    assert_eq!(region.set_name(&[1; 255]), 0);
    let original = region.state().name.as_ptr();
    for name in [b"fontMap".as_slice(), b"", &[3; 255]] {
        assert_eq!(region.set_name(name), 0);
        let guard = region.state();
        assert_eq!(guard.name, name);
        assert_eq!(guard.name.as_ptr(), original);
    }
    region.state().memory = Some(());
    assert_eq!(region.set_name(b"other"), -EINVAL);
    assert_eq!(region.state().name, &[3; 255]);
}
""")
