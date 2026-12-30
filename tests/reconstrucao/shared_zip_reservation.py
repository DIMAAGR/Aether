"""AET-241. Check the actual Deflate reservation without allocating the payload."""

from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
import unittest


SOURCE = Path(__file__).resolve().parents[2] / "src/shared/codecs/zip/extraction.rs"

PROBE = """
struct Entry {
    compressed_size: u64,
    size: u64,
}

fn main() {
    let values = [
        0, 1, 2, 3, 4095, 4096, 65535, 65536, 65537,
        u64::MAX / 3 - 1, u64::MAX / 3, u64::MAX / 3 + 1,
        u64::MAX - 1, u64::MAX,
    ];
    let mut cases = 0;
    for compressed_size in values {
        for size in values {
            for limit in values {
                if size > limit {
                    continue;
                }
                let entry = Entry { compressed_size, size };
                let actual = RESERVATION;
                let original = compressed_size.saturating_mul(3)
                    .max(compressed_size).min(size).min(limit) as usize;
                assert_eq!(actual, original, "{compressed_size}, {size}, {limit}");
                cases += 1;
            }
        }
    }
    assert_eq!(cases, 1470);
    println!("admitted combinations checked = {cases}");
}
"""


class SharedZipReservation(unittest.TestCase):
    def test_initial_capacity(self):
        source = SOURCE.read_text(encoding="utf-8")
        reader = source.split("pub(crate) fn read(&self,", 1)[1]
        admission = source.split("fn admitted(", 1)[1].split("pub(crate) fn read_stream", 1)[0]
        self.assertIn("if entry.size > limit {", admission)
        self.assertLess(reader.index("self.admitted(entry, limit)?"), reader.index("let initial ="))
        expression = reader.split("let initial =", 1)[1].split(";", 1)[0].strip()
        with TemporaryDirectory(prefix="aet241zip-") as tmp:
            binary = Path(tmp) / "reservation"
            subprocess.run(
                ["rustc", "--edition=2021", "-", "-o", binary],
                input=PROBE.replace("RESERVATION", expression),
                text=True,
                check=True,
            )
            subprocess.run([binary], check=True)
        self.assertEqual(len(re.findall(r"[.](?:min|max)\s*\(", expression)), 1)
