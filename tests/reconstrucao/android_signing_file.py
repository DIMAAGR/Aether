"""Compile the real ZIP directory lookup with Android's file signing reader."""
from pathlib import Path
import os
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
ZIP = ROOT / "src/shared/codecs/zip"
SIGNING = ROOT / "src/subsystems/android/package/settings/signing"


def function(source, name, indent=""):
    start = source.index("fn " + name + "(")
    end = source.index("\n" + indent + "}", start)
    return source[start:end] + "\n}"


def main():
    directory = (ZIP / "directory.rs").read_text()
    types = (ZIP / "mod.rs").read_text()
    little = (ZIP.parent / "binary/little_endian.rs").read_text()
    with tempfile.TemporaryDirectory() as tmp:
        base = Path(tmp)
        archive = base / "empty.zip"
        archive.write_bytes(b"PK\x05\x06" + bytes(16) + b"\x03\0abc")
        bad = base / "invalid.zip"
        bad.write_bytes(b"PK\x05\x06" + bytes(12) + b"\xff" * 4 + bytes(2))
        source = base / "pilot.rs"
        binary = base / "pilot"
        constants = "\n".join(line for line in directory.splitlines()
                              if line.startswith(("pub(super) const EOCD_", "pub(super) const MAX_COMMENT")))
        source.write_text(f"""
mod shared {{ pub mod codecs {{ pub mod zip {{
    use std::fmt;
    {types[types.rindex("#[derive", 0, types.index("pub(crate) enum ZipErrorKind")):types.index("fn malformed")]}
    {constants}
    {function(little, "u16_at")}
    {function(little, "u32_at")}
    {function(directory, "find_eocd")}
    pub(crate) struct ZipArchive;
    impl ZipArchive {{
        pub(crate) {function(directory, "directory_offset_from_file", "    ")}
    }}
}} }} }}
#[path = "{SIGNING / 'file.rs'}"]
mod file;
#[test]
fn zip_offsets() {{
    use shared::codecs::zip::ZipArchive;
    use std::fs::File;
    let empty = File::open("{archive}").unwrap();
    assert_eq!(ZipArchive::directory_offset_from_file(&empty).unwrap(), 0);
    let bad = File::open("{bad}").unwrap();
    assert_eq!(ZipArchive::directory_offset_from_file(&bad).unwrap_err().kind(),
               std::io::ErrorKind::InvalidData);
}}
""")
        subprocess.run(["rustc", "--edition=2024", "--test", source, "-o", binary], check=True)
        subprocess.run([binary], env=dict(os.environ, TMPDIR=tmp), check=True)


class AndroidSigningFile(unittest.TestCase):
    def test_directory_and_signing_contracts(self):
        main()


if __name__ == "__main__":
    main()
