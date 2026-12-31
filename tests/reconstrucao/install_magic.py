"""Exercise the private initial-data frame with literal wire expectations."""
import unittest

from .installd import BASE, protocol


class InstallMagic(unittest.TestCase):
    def test_header(self):
        source = (BASE / "initial.rs").read_text()
        self.assertEqual(source.count('b"ICD1"'), 1)
        protocol(r"""
fn main() {
    let volume = (0x100000001u64, 0x800000002u64);
    let requests = [DataRequest(args("dev.one"))];
    let mut frame = initial::encode(volume, &requests).unwrap();
    assert_eq!(&frame[..4], b"ICD1");
    assert_eq!(&frame[4..12], &volume.0.to_le_bytes());
    assert_eq!(&frame[12..20], &volume.1.to_le_bytes());
    assert_eq!(&frame[20..24], &1i32.to_le_bytes());
    assert_eq!(initial::decode(&frame, volume).unwrap(), [args("dev.one")]);
    for end in 0..24 {
        assert!(initial::decode(&frame[..end], volume).is_err());
    }
    for bad in [(0, volume.1), (volume.0, 0)] {
        assert_eq!(initial::decode(&frame, bad).unwrap_err().kind(), std::io::ErrorKind::InvalidData);
    }
    for i in 0..4 {
        frame[i] ^= 1;
        assert_eq!(initial::decode(&frame, volume).unwrap_err().kind(), std::io::ErrorKind::InvalidData);
        frame[i] ^= 1;
    }
}
""")
