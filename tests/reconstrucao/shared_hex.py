"""AET-241. Exercise the canonical lowercase representation independently."""
import unittest

from .selecao import ROOT, function, pilot


def hex_functions():
    source = (ROOT / "src/shared/algorithms/digest.rs").read_text()
    return "\n".join(function(source, name) for name in ("hex_text", "hex"))


def hex_module():
    return "mod shared { pub mod algorithms { pub mod digest {\n" + hex_functions() + "\n} } }\n"


class SharedHex(unittest.TestCase):
    def test_representation(self):
        pilot(hex_module() + r"""
use shared::algorithms::digest::{hex, hex_text};

fn main() {
    for width in [0usize, 4, 8, 12, 32, 63, 64, 65] {
        let value: String = "0123456789abcdef".chars().cycle().take(width).collect();
        assert!(hex_text(&value, width));
        assert!(!hex_text(&value, width + 1));
        assert_eq!(hex(&value), width == 64);
    }
    for invalid in ["A", "F", "g", "-", "+", " ", "\n", "\0", "é", "０"] {
        let fill = "0".repeat(64 - invalid.len());
        for value in [format!("{invalid}{fill}"), format!("{fill}{invalid}")] {
            assert_eq!(value.len(), 64);
            assert!(!hex_text(&value, 64));
            assert!(!hex(&value));
        }
    }
}
""")
