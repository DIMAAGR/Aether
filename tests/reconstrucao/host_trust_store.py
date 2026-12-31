"""Compare the fixed macOS root bundle reader without emitting its contents."""
import json
import unittest

from .selecao import ROOT, pilot


class HostTrustStore(unittest.TestCase):
    def test_system_roots_pem(self):
        path = ROOT / "src/platforms/macos/trust_store.rs"
        pilot("#[path = " + json.dumps(str(path)) + r"""]
mod trust_store;

fn main() {
    let expected = std::fs::read_to_string("/etc/ssl/cert.pem");
    let actual = trust_store::system_roots_pem();
    match (expected, actual) {
        (Ok(original), Ok(found)) => assert!(found == original, "bundle changed"),
        (Err(original), Err(found)) => {
            assert_eq!(found.kind(), original.kind());
            assert_eq!(found.raw_os_error(), original.raw_os_error());
        }
        _ => panic!("reader and system file disagree"),
    }
}
""", features=("keystore",))
