"""The Linux socket ABI uses byte offsets, Binder uses fixed-width field indices."""
import unittest

from .selecao import ROOT, function, pilot


LINUX = ROOT / "src/subsystems/linux"
CODEC = ROOT / "src/shared/codecs/binary/little_endian.rs"
WORDS = f'''mod shared {{ pub mod codecs {{ pub mod binary {{
    #[path="{CODEC}"] pub mod little_endian;
}} }} }}
'''


def socket_reader(source):
    return next(line for line in source.splitlines() if line.endswith("::u64_at as read_u64;"))


class LinuxWords(unittest.TestCase):
    def test_offsets(self):
        sockets = (LINUX / "sockets/mod.rs").read_text()
        binder = (LINUX / "binder/mod.rs").read_text()
        field = function(binder, "u64_field")
        self.assertIn("little_endian::u64_at", field)
        self.assertNotIn("fn read_u64(", sockets)
        pilot(WORDS + socket_reader(sockets) + "\n" + field + r"""
fn main() {
    let mut bytes = vec![0xff];
    for value in [0u64, 1, 2, 3, 4, 5, 6, 0xfedc_ba98_7654_3210] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    let fields = &bytes[1..];
    assert_eq!(u64_field(fields, 0), 0);
    assert_eq!(u64_field(fields, 1), 1);
    assert_eq!(u64_field(fields, 7), 0xfedc_ba98_7654_3210);
    assert_eq!(read_u64(&bytes, 0), 0xff);
    assert_eq!(read_u64(&bytes, 9), 1);
    assert_eq!(read_u64(&bytes, bytes.len() - 8), 0xfedc_ba98_7654_3210);
}
""")
