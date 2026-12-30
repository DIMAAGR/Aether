"""Compare the guest's single-block gzip representation with an independent reader."""
import gzip
import struct
import subprocess
import tempfile
import unittest
import zlib
from pathlib import Path

from .selecao import ROOT, function


class ProcfsGzip(unittest.TestCase):
    def test_single_block(self):
        proc = (ROOT / "src/subsystems/linux/procfs.rs").read_text()
        encoder = function(proc, "gzip_stored")
        config = proc[proc.index("const KERNEL_CONFIG:"):proc.index("/// gzip (")]
        checksum = ROOT / "src/shared/algorithms/checksum.rs"
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "main.rs").write_text(f'''mod shared {{ pub mod algorithms {{
    #[path="{checksum}"] pub mod checksum;
}} }}
{config}
{encoder}
''' + r"""
fn main() {
    let data = if std::env::args().len() == 1 {
        KERNEL_CONFIG.to_vec()
    } else {
        std::fs::read("input").unwrap()
    };
    std::fs::write("frame", gzip_stored(&data)).unwrap();
    std::fs::write("plain", data).unwrap();
}
""")
            subprocess.run(["rustc", "--edition=2024", "-Adead_code", "main.rs"],
                           cwd=root, check=True)
            for data in (None, b"", b"123456789", bytes(range(256)), b"\xff" * 65535):
                with self.subTest(size=len(data) if data is not None else "kernel"):
                    args = ["./main"]
                    if data is not None:
                        (root / "input").write_bytes(data)
                        args.append("input")
                    subprocess.run(args, cwd=root, check=True)
                    plain = (root / "plain").read_bytes()
                    if data is not None:
                        self.assertEqual(plain, data)
                    size = len(plain)
                    expected = (bytes.fromhex("1f8b080000000000000301")
                                + struct.pack("<HH", size, size ^ 0xffff) + plain
                                + struct.pack("<II", zlib.crc32(plain), size))
                    frame = (root / "frame").read_bytes()
                    self.assertEqual(frame, expected)
                    self.assertEqual(gzip.decompress(frame), plain)
            (root / "input").write_bytes(bytes(65536))
            refused = subprocess.run(["./main", "input"], cwd=root, stderr=subprocess.PIPE)
            self.assertEqual(refused.returncode, 101)
            self.assertIn("configuração do kernel cabe em um bloco".encode(), refused.stderr)
        self.assertIn("crate::shared::algorithms::checksum::crc32(data)", encoder)
        self.assertNotIn("0xedb8_8320", encoder.lower())
