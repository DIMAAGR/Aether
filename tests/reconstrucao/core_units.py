"""Static units, Android UID boundary and activation key from Core contracts."""
import unittest

from .selecao import ROOT, function, pilot


CORE = ROOT / "src/core"


def declaration(path, name):
    source = (CORE / "constants" / path).read_text()
    return next(line for line in source.splitlines() if f"const {name}:" in line)


class CoreUnits(unittest.TestCase):
    def test_contract_values(self):
        contracts = CORE / "contracts"
        guest = (contracts / "guest_files.rs").read_text()
        start = guest.index("pub(crate) const fn at_or_above_app_uid(")
        uid = guest[start:guest.index("\n}", start) + 2]
        trace = function((contracts / "mod.rs").read_text(), "activation_trace_key")
        units = "\n".join(declaration("units/bytes.rs", n) for n in ("KIB", "MIB"))
        ids = "\n".join(declaration("android/identity.rs", n) for n in (
            "PER_USER_RANGE", "FIRST_APPLICATION_UID"))
        env = declaration("environment/mod.rs", "TEST_ACTIVATION_TRACE")
        pilot("mod core {\npub mod constants {\npub mod units {\n" + units
              + "\n}\npub mod environment {\n" + env
              + "\n}\n}\n}\nmod identity {\n" + ids
              + "\n}\nmod bytes {\n" + (contracts / "bytes.rs").read_text()
              + "\n}\n" + trace + "\n" + uid + r"""
fn main() {
    use bytes::{kibibytes, mebibytes};
    const K: u64 = kibibytes(1);
    const M: u64 = mebibytes(1);
    assert_eq!((K, M), (1024, 1_048_576));
    for n in [0, 1, 16, 1024, u64::MAX >> 20] {
        assert_eq!(kibibytes(n), n << 10);
        assert_eq!(mebibytes(n), n << 20);
    }
    assert_eq!(kibibytes(u64::MAX >> 10), u64::MAX & !1023);
    for user in [0, 1, 42] {
        let base = user * 100_000;
        for app in [0, 1000, 9999] {
            assert!(!at_or_above_app_uid(base + app));
        }
        for app in [10_000, 19_999, 20_000, 99_999] {
            assert!(at_or_above_app_uid(base + app));
        }
        assert!(!at_or_above_app_uid(base + 100_000));
    }
    assert_eq!(activation_trace_key(), std::ffi::OsStr::new("AETHER_TEST_ACTIVATION_TRACE"));
}
""")
