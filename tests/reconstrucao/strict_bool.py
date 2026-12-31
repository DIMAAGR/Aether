"""Check strict Binder flags against the independent configuration decoder."""
import unittest

from .constant_modules import pilot
from .selecao import ROOT, function

ANDROID = ROOT / "src/subsystems/android"


class StrictBool(unittest.TestCase):
    def test_cursor(self):
        config = (ANDROID / "activity/configuration.rs").read_text()
        facade = (ANDROID / "facades/mod.rs").read_text()
        reference = function(config, "present").removeprefix("pub(super) ")
        pilot(f"""
use std::io::{{self, ErrorKind}};
use crate::core::constants::android::binder::TYPE_FD;
use crate::core::constants::android::parcel::EX_BAD_PARCELABLE;
#[path="{ANDROID}/binder/wire.rs"] mod wire;
use wire::Reader;
enum Refusal {{ Exception(i32, String) }}
{function(config, "bad")}
{reference}
{function(facade, "malformed")}
""" + r"""
fn main() {
    for value in [i32::MIN, -1, 0, 1, 2, i32::MAX] {
        let bytes = [99i32.to_le_bytes(), value.to_le_bytes(), 37i32.to_le_bytes()].concat();
        for end in [4, 5, 6, 7, 8, 12] {
            let mut actual = Reader::new(&bytes[..end]);
            let mut reference = Reader::new(&bytes[..end]);
            assert_eq!(actual.i32().unwrap(), 99);
            assert_eq!(reference.i32().unwrap(), 99);
            let previous = present(&mut reference);
            let current = actual.strict_bool();
            assert_eq!(current.as_ref().map_err(io::Error::kind),
                       previous.as_ref().map_err(io::Error::kind));
            assert_eq!(actual.position(), reference.position());
            assert_eq!(actual.position(), if end < 8 { 4 } else { 8 });
            if end >= 8 && (value == 0 || value == 1) {
                assert_eq!(current.unwrap(), value == 1);
            } else {
                let err = current.unwrap_err();
                assert_eq!(err.kind(), ErrorKind::InvalidData);
                let Refusal::Exception(code, text) = malformed(err);
                assert_eq!(code, -2);
                assert_eq!(text, "malformed request");
            }
            if end == 12 { assert_eq!(actual.i32().unwrap(), 37); }
        }
    }
}
""")

    def test_routes(self):
        for leaf, count in [
            ("facades/notification", 13), ("facades/alarm", 3),
            ("display/window_parcels/layout", 9), ("display/window_parcels/response", 3),
        ]:
            text = (ANDROID / (leaf + ".rs")).read_text()
            self.assertEqual(text.count(".strict_bool()"), count, leaf)
            self.assertNotRegex(text, r"fn (boolean|present)\(")
            if leaf.endswith("/alarm"):
                self.assertEqual(text.count(".strict_bool().map_err(malformed)?"), count)
