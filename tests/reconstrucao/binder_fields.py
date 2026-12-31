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
