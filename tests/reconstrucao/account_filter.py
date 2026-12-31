"""Count filtered account records without changing the existing reply prefix."""
import struct
import unittest

from .constant_modules import pilot
from .selecao import ROOT, function


def account_bytes(name, kind):
    result = bytearray(struct.pack("<i", 1))
    for value in name, kind:
        data = value.encode("utf-16-le")
        result.extend(struct.pack("<i", len(data) // 2))
        result.extend(data + bytes(2))
        result.extend(bytes(-len(result) % 4))
    return result + struct.pack("<i", -1)


class AccountFilter(unittest.TestCase):
    def test_accounts(self):
        root = ROOT / "src/subsystems/android"
        source = (root / "facades/accounts/protocol.rs").read_text()
        self.assertNotIn("write_filtered", source)
        self.assertEqual(source.count("reply.counted("), 3)
        writer = function(source, "write_accounts")
        encoded = account_bytes("A", "Ω") + account_bytes("🦀", "Ω") + account_bytes("A", "Ω")
        pilot(f"""
use crate::core::constants::android::binder::TYPE_FD;
#[path="{root}/binder/wire.rs"] mod wire;
use wire::Writer;
struct AccountRecord {{ name: String, account_type: String }}
{writer}
""" + r"""
fn main() {
    let names = ["A", "skip", "🦀", "A"].map(|name| AccountRecord {
        name: name.into(), account_type: "Ω".into()
    });
    for visible in [false, true] {
        let mut visits = Vec::new();
        let mut out = Writer { bytes: vec![4, 3, 2, 1] };
        write_accounts(&mut out, names.iter().filter(|record| {
            visits.push(record.name.clone());
            visible && record.name != "skip"
        }));
        assert_eq!(visits, ["A", "skip", "🦀", "A"]);
        let mut expected = vec![4, 3, 2, 1, if visible { 3 } else { 0 }, 0, 0, 0];
        if visible { expected.extend_from_slice(&""" + str(list(encoded)) + r"""); }
        assert_eq!(out.bytes, expected);
    }
}
""")
