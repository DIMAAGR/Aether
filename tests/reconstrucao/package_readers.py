"""Focused checks for resource strings and APK read diagnostics."""
import unittest

from .constant_modules import pilot
from .package_split import diagnostics
from .selecao import ROOT


class PackageReaders(unittest.TestCase):
    def test_read_error(self):
        diagnostics(r"""
let mut buf = [0; 2];
let err = std::io::Read::read_exact(&mut &b"x"[..], &mut buf).unwrap_err();
assert_eq!(err.kind(), std::io::ErrorKind::UnexpectedEof);
let message = err.to_string();
let mapped = ApkError::read(err);
assert_eq!(mapped.kind, ErrorKind::Read);
assert_eq!(mapped.message, message);
assert_eq!(mapped.to_string(), format!("leitura: {message}"));
""")

    def test_strings(self):
        pilot(r"""
mod shared { pub mod codecs { pub mod binary {
    #[path="@SRC/shared/codecs/binary/little_endian.rs"] pub mod little_endian;
}}}
#[path="@SRC/subsystems/android/package/axml.rs"] mod axml;
#[path="@SRC/subsystems/android/package/resource_table.rs"] mod resource_table;
const ID: u32 = 0x7f010000;

fn chunk(kind: u16, header: u16, mut bytes: Vec<u8>) -> Vec<u8> {
    let size = (bytes.len() as u32).to_le_bytes();
    bytes[..2].copy_from_slice(&kind.to_le_bytes());
    bytes[2..4].copy_from_slice(&header.to_le_bytes());
    bytes[4..8].copy_from_slice(&size);
    bytes
}
fn table(configurations: &[(u16, &[u32])]) -> Vec<u8> {
    let mut pool = vec![0; 36];
    pool[8] = 2;
    pool[17] = 1;
    pool[20] = 36;
    pool[32] = 4;
    pool.extend([1, 1, b'A', 0, 1, 1, b'B', 0]);
    let mut package = vec![0; 288];
    package[8] = 127;
    for &(density, words) in configurations {
        let mut entry = vec![0; 88];
        entry[8] = 1;
        entry[12] = 1;
        entry[16] = 88;
        entry[20] = 64;
        entry[34..36].copy_from_slice(&density.to_le_bytes());
        for value in words { entry.extend(value.to_le_bytes()); }
        package.extend(chunk(0x201, 84, entry));
    }
    let mut top = vec![0; 12];
    top[8] = 1;
    top.extend(chunk(1, 28, pool));
    top.extend(chunk(0x200, 288, package));
    chunk(2, 12, top)
}
fn main() {
    use resource_table::strings;
    let scalar = [8, 0, 8 | 3 << 24, 0];
    let bag = [16 | 1 << 16, 0, 0, 2, 1, 8 | 3 << 24, 1, 2, 8 | 3 << 24, 0];
    let values = table(&[(0, &bag)]);
    assert_eq!(strings(&table(&[(0, &scalar)]), ID).unwrap(), ["A"]);
    assert_eq!(strings(&values, ID).unwrap(), ["B", "A"]);
    assert_eq!(strings(&values, ID + 1), None);
    assert_eq!(strings(&table(&[]), ID), None);
    assert_eq!(strings(&table(&[(320, &scalar)]), ID), None);
    assert_eq!(strings(&table(&[(0, &scalar), (320, &scalar)]), ID), None);
    assert_eq!(strings(&table(&[(0, &[8, 0, 8 | 0x12 << 24, 0])]), ID), None);
    assert_eq!(strings(&table(&[(0, &[8, 0, 8 | 3 << 24, 2])]), ID), None);
    for end in 0..values.len() { assert_eq!(strings(&values[..end], ID), None); }
}
""".replace("@SRC", str(ROOT / "src")))
