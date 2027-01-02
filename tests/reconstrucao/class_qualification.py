"""AET-241. Keep manifest and projected class names on one Android rule."""
import unittest

from .selecao import PACKAGE, function, pilot


def qualification():
    return function((PACKAGE / "manifest.rs").read_text(), "qualify").removeprefix("pub(super) ") + "\n"


class ClassQualification(unittest.TestCase):
    def test_names(self):
        source = (PACKAGE / "app_info/attributes.rs").read_text()
        wrapper = function(source, "class_name").removeprefix("pub(super) ")
        pilot(qualification() + wrapper + r"""
fn main() {
    let package = "dev.one";
    assert_eq!(qualify(package, ""), "dev.one.");
    assert_eq!(class_name(package, None), None);
    assert_eq!(class_name(package, Some(String::new())), None);
    for (raw, expected) in [
        (".Main", "dev.one.Main"), ("Main", "dev.one.Main"),
        (".", "dev.one."), ("..Nome", "dev.one..Nome"),
        ("x.", "x."), ("a.A", "a.A"), ("Ü", "dev.one.Ü"),
    ] {
        let owned = raw.to_owned();
        assert_eq!(qualify(package, raw), expected);
        assert_eq!(qualify(package, &owned), expected);
        let address = owned.as_ptr();
        let name = class_name(package, Some(owned)).unwrap();
        assert_eq!(name, expected);
        if raw.contains('.') && !raw.starts_with('.') {
            assert_eq!(name.as_ptr(), address);
        }
    }
}
""")
        self.assertIn("qualify(package, name)", wrapper)
        self.assertNotIn("format!", wrapper)
