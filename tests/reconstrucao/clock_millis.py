"""Check the shared conversion without a host clock or Android boot."""

from pathlib import Path
import subprocess
import tempfile
import unittest


class ClockMillis(unittest.TestCase):
    def test_checked_conversion(self):
        root = Path(__file__).resolve().parents[2] / "src/core"
        with tempfile.TemporaryDirectory() as work:
            source = Path(work) / "main.rs"
            binary = Path(work) / "clock"
            source.write_text(f"""
mod core {{
    pub mod constants {{
        #[path = "{root}/constants/units/mod.rs"]
        pub mod units;
    }}
    pub mod foundation {{
        #[path = "{root}/foundation/time.rs"]
        pub mod time;
    }}
}}
""" + """
use crate::core::foundation::time::clock_millis;
fn main() {
    for (s, ns, expected) in [(0, 0, 0), (0, 999_999, 0),
        (12, 345_999_999, 12345), (1, 999_999_999, 1999),
        (i64::MAX / 1000, 807_999_999, i64::MAX)] {
        assert_eq!(clock_millis(s, ns).unwrap(), expected);
    }
    for (s, ns) in [(-1, 0), (0, -1), (0, 1_000_000_000),
        (i64::MAX / 1000, 808_000_000), (i64::MAX / 1000 + 1, 0)] {
        assert_eq!(clock_millis(s, ns).unwrap_err().kind(), std::io::ErrorKind::InvalidData);
    }
}
""")
            subprocess.run(["rustc", "--edition=2024", source, "-o", binary], check=True)
            subprocess.run([binary], check=True)
