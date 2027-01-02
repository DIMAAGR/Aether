"""Check strict Binder flags against the independent configuration decoder."""
import unittest

from .constant_modules import pilot
from .selecao import ROOT, function

ANDROID = ROOT / "src/subsystems/android"


def strict_reader():
    """Use the wire implementation even in pilots with synthetic word readers."""
    wire = (ANDROID / "binder/wire.rs").read_text()
    start = wire.index("    pub(crate) fn strict_bool(")
    end = wire.index("\n    }", start) + len("\n    }")
    return ("\nuse std::io::ErrorKind;\n" + function(wire, "invalid")
            + "\nimpl Reader<'_> {\n" + wire[start:end] + "\n}\n")


class StrictBool(unittest.TestCase):
    def test_authority_markers(self):
        authority = ANDROID / "activity/authority"
        requests = (authority / "requests.rs").read_text()
        dispatch = (authority / "neighbors/providers/dispatch.rs").read_text()
        pilot(f"""
use std::io;
use crate::core::constants::android::binder::TYPE_FD;
use crate::core::constants::android::parcel::EX_BAD_PARCELABLE;
#[path="{ANDROID}/binder/wire.rs"] mod wire;
use wire::Reader;
#[derive(Debug)] enum Refusal {{ Exception(i32,String) }}
{function(requests, "malformed").removeprefix("pub(super) ")}
""" + r"""
mod provider {
    use super::*;
    pub fn read_uri(r:&mut Reader<'_>)->Result<String,Refusal>{
        assert_eq!(r.i32().unwrap(),71); Ok("uri".into())
    }
}
""" + function(dispatch, "nullable_uri") + r"""
fn main(){
    for marker in [-1_i32,0,1,2,i32::MAX] {
        let bytes=[marker.to_le_bytes(),71_i32.to_le_bytes()].concat();
        let mut r=Reader::new(&bytes);
        match (marker,nullable_uri(&mut r)){
            (0,Ok(None))=>{},
            (1,Ok(Some(s)))=>assert_eq!(s,"uri"),
            (_,Err(Refusal::Exception(-2,s))) if marker!=0 && marker!=1=>assert_eq!(s,"malformed request"),
            _=>panic!(),
        }
        if marker!=1 {assert_eq!(r.i32().unwrap(),71);}
        assert!(r.is_empty());
    }
}
""")
        for name, count in [("package_installer", 1), ("senders", 3),
                            ("broadcasts/delivery", 1), ("broadcasts/filters", 1),
                            ("neighbors/changes", 1), ("neighbors/screens", 2),
                            ("neighbors/providers/dispatch", 1)]:
            source = (authority / (name + ".rs")).read_text()
            self.assertEqual(source.count("request.strict_bool().map_err(malformed)?"), count, name)
            if name == "package_installer":
                self.assertIn("let for_transferred = request.i32().map_err(malformed)? != 0;", source)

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

    def test_marked(self):
        channels = (ANDROID / "facades/channels/protocol.rs").read_text()
        marked = function(channels, "marked")
        pilot(f"""
use std::io;
use crate::core::constants::android::binder::TYPE_FD;
#[path="{ANDROID}/binder/wire.rs"] mod wire;
use wire::{{Reader, Writer}};
{function(channels, "invalid")}
{marked}
""" + r"""
fn original(r: &mut Reader<'_>) -> io::Result<Option<String>> {
    match r.i32()? {
        0 => Ok(None),
        1 => r.string().map(Some),
        _ => Err(io::ErrorKind::InvalidData.into()),
    }
}
fn main() {
    for flag in [i32::MIN, -1, 0, 1, 2, i32::MAX] {
        for value in [None, Some(""), Some("a😀")] {
            let mut w = Writer::default();
            w.i32(99).i32(flag);
            if flag != 0 { w.nullable_string(value); }
            w.i32(37);
            for end in 4..=w.bytes.len() {
                let mut actual = Reader::new(&w.bytes[..end]);
                let mut expected = Reader::new(&w.bytes[..end]);
                actual.i32().unwrap();
                expected.i32().unwrap();
                let result = marked(&mut actual).map_err(|e| e.kind());
                assert_eq!(result, original(&mut expected).map_err(|e| e.kind()));
                assert_eq!(actual.position(), expected.position());
                if end == w.bytes.len() && matches!(flag, 0 | 1) && result.is_ok() {
                    assert_eq!(result.unwrap().as_deref(), if flag == 0 { None } else { value });
                    assert_eq!(actual.i32().unwrap(), 37);
                }
            }
        }
    }
}
""")
        self.assertEqual(marked.count("request.strict_bool()?"), 1)

    def test_layout_params(self):
        session = (ANDROID / "display/window_session/protocol.rs").read_text()
        read = function(session, "layout_params")
        pilot(f"""
use std::io;
use crate::core::constants::android::binder::TYPE_FD;
use crate::core::constants::android::parcel::{{EX_BAD_PARCELABLE, EX_UNSUPPORTED_OPERATION}};
#[path="{ANDROID}/binder/wire.rs"] mod wire;
use wire::Reader;
mod session {{
use super::*;
{function(session, "refused")}
{function(session, "malformed")}
{read}
}}
""" + r"""
#[derive(Debug, PartialEq)]
struct Refusal { exception: i32, reason: String }
#[derive(Debug, PartialEq)]
struct LayoutParams(i32);
impl LayoutParams {
    fn read(reader: &mut Reader<'_>) -> io::Result<Self> {
        match reader.i32()? {
            -7 => Err(io::ErrorKind::Unsupported.into()),
            -2 => Err(io::ErrorKind::InvalidData.into()),
            value => Ok(Self(value)),
        }
    }
}
fn main() {
    for flag in [i32::MIN, -1, 0, 1, 2, i32::MAX] {
        for payload in [37i32, -2, -7] {
            let bytes = [99i32.to_le_bytes(), flag.to_le_bytes(), payload.to_le_bytes()].concat();
            for end in 4..=bytes.len() {
                let mut reader = Reader::new(&bytes[..end]);
                assert_eq!(reader.i32().unwrap(), 99);
                let result = session::layout_params(&mut reader);
                let complete = end == 12 && flag == 1;
                let unsupported = complete && payload == -7;
                if end >= 8 && flag == 0 {
                    assert_eq!(result, Ok(None));
                } else if complete && payload == 37 {
                    assert_eq!(result, Ok(Some(LayoutParams(37))));
                } else {
                    let reason = if unsupported { "unsupported parcel content" } else { "malformed request" };
                    assert_eq!(result.unwrap_err(), Refusal {
                        exception: if unsupported { -7 } else { -2 }, reason: reason.into(),
                    });
                }
                assert_eq!(reader.position(), if complete { 12 } else if end >= 8 { 8 } else { 4 });
                if end == 12 && flag != 1 { assert_eq!(reader.i32().unwrap(), payload); }
            }
        }
    }
}
""")
        self.assertEqual(read.count("request.strict_bool().map_err(malformed)?"), 1)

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
