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
    def test_guest_headers(self):
        # The offsets are from the guest layouts. Decode independent unaligned
        # input and compare against Python's integer conversion at each site.
        fields = {
            "signals/actions": [("data", 64, i) for i in (0, 8, 16, 24)],
            "signals/alt_stack": [("encoded", 64, i) for i in (0, 16)],
            "network_config": [("attr", 64, i) for i in (0, 8, 16, 24)] + [("owner", 32, 4)],
            "binder/ioctl": [("info", 32, 0), ("object", 32, 4), ("object", 64, 8), ("object", 64, 16)],
            "capabilities": [("request", 32, 0)],
            "sockets/inet/messages": [("header", 32, 8)],
            "sockets/endpoints": [("address", 32, "i")],
            "ashmem": [("blob", 32, "i * 4")],
        }
        raw = bytes(range(128, 217))
        checks = []
        for path, layout in fields.items():
            source = (LINUX / (path + ".rs")).read_text()
            for name, width, position in layout:
                ref = "" if name == "blob" else "&"
                call = f"u{width}_at({ref}{name}, {position})"
                self.assertIn(call, source, path)
                indices = {"i": [0, 4, 8], "i * 4": [0, 1, 2, 7, 12, 13, 14]}
                for index in indices.get(position, [0]):
                    offset = position if isinstance(position, int) else index * (4 if name == "blob" else 1)
                    value = int.from_bytes(raw[1 + offset:1 + offset + width // 8], "little")
                    checks.append(f"{{ let {name} = &raw[1..]; let i = {index}usize; let _ = i;"
                                  f" assert_eq!({call}, {value}u{width}); }}")
        pilot(WORDS + "use shared::codecs::binary::little_endian::{u32_at, u64_at};\n"
              + f"fn main() {{ let raw: [u8; {len(raw)}] = {list(raw)};\n"
              + "\n".join(checks) + "}")

    def test_vector_fields(self):
        vectors = (LINUX.parent / "guest_abi/iovec.rs").read_text()
        events = function((LINUX / "fd_events.rs").read_text(), "poll")
        self.assertIn("u64_at(row, 0)", vectors)
        self.assertIn("u64_at(row, 8)", vectors)
        self.assertIn("u16_at(row, 4)", events)
        pilot(WORDS + "mod iovec {\n" + vectors + "\n}\n" + r"""
fn main() {
    let mut bytes = vec![0xab];
    for entry in [(u64::MAX, 0u64), (1, 0x80ff00aa01234567)] {
        bytes.extend_from_slice(&entry.0.to_le_bytes());
        bytes.extend_from_slice(&entry.1.to_le_bytes());
    }
    assert_eq!(iovec::entries(&bytes[1..]).collect::<Vec<_>>(),
               [(usize::MAX, 0), (1, 0x80ff00aa01234567)]);
    assert_eq!(iovec::entries(&[]).len(), 0);
}
""")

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
