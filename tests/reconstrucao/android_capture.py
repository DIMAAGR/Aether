"""Compile the Android fixture reader and check every captured wire payload."""
import unittest

from .selecao import ROOT, pilot


class AndroidCapture(unittest.TestCase):
    def test_fields(self):
        base = ROOT / "src/subsystems/android"
        owner = base / "capture.rs"
        self.assertIn("#[cfg(test)]\nmod capture;", (base / "mod.rs").read_text())
        # Whole-file oracles in tests.rs stay independent of this reader.
        for name in ("activity/mod", "package/authority/mod", "package/parcel_info/mod"):
            with self.subTest(name=name):
                source = (base / (name + ".rs")).read_text()
                self.assertIn("::capture::", source)
                self.assertNotRegex(source, r"\bfn (?:field|hex)\b")

        def setup(directory):
            for name in ("r1-counter-captures.txt", "r1-counter-captures-g9.txt"):
                data = (ROOT / "tests/fixtures/quickcore" / name).read_bytes()
                (directory / name).write_bytes(data)
                with (directory / (name + ".expected")).open("wb") as expected:
                    for line in data.decode().splitlines():
                        if not line or line.startswith("#"):
                            continue
                        fields = dict(part.split("=", 1) for part in line.split() if "=" in part)
                        payload = bytes.fromhex(fields["hex"])
                        expected.write(len(payload).to_bytes(4, "little"))
                        expected.write(payload)

        pilot(f'#[path="{owner}"] mod capture;\n' + r"""
use capture::{field, hex};

fn main() {
    assert_eq!(field("ids=8  id=9 id=10","id"),Some("9"));
    assert_eq!(field("key=value","k"),None);
    assert_eq!(field("key=","key"),Some(""));
    assert_eq!(hex("00abCDef"),[0,171,205,239]);
    let mut count=0;
    for name in ["r1-counter-captures.txt","r1-counter-captures-g9.txt"] {
        let mut expected=std::fs::read(format!("{name}.expected")).unwrap().into_iter();
        for line in std::fs::read_to_string(name).unwrap().lines() {
            if line.is_empty() || line.starts_with('#') {continue}
            let payload=hex(field(line,"hex").unwrap());
            let size=u32::from_le_bytes(std::array::from_fn(|_|expected.next().unwrap()));
            assert_eq!(payload.len(),size as usize);
            assert!(payload.into_iter().eq(expected.by_ref().take(size as usize)));
            count+=1;
        }
        assert_eq!(expected.next(),None);
    }
    assert_eq!(count,234);
}
""", setup)
