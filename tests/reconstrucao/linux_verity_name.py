"""Check the object-store filename and its allocation budget in isolation."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function, pilot


class VerityName(unittest.TestCase):
    def test_exact_names(self):
        store = (ROOT / "src/subsystems/linux/verity/store.rs").read_text()
        digest = (ROOT / "src/shared/algorithms/digest.rs").read_text()
        pilot(FRESH_COUNTER + """
type Hash = [u8; 32];
mod shared { pub mod algorithms { pub mod digest {
""" + function(digest, "append_hex") + """
}}}
""" + function(store, "object_name") + """
fn main() {
    for prefix in [b"m-", b"b-"] {
        for block in 0..8 {
            let bytes: Hash = std::array::from_fn(|i| (32 * block + i) as u8);
            let mut expected = prefix.to_vec();
            for b in bytes { expected.extend(format!("{b:02x}").bytes()); }
            let before = FRESH.load(Relaxed);
            let actual = object_name(prefix, &bytes);
            let count = FRESH.load(Relaxed) - before;
            assert_eq!(actual, expected);
            assert_eq!(count, 1);
        }
    }
}
""")
