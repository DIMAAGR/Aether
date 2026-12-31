"""Exercise IBulkCursor dispatch and compare observation with strict interface checks."""
import unittest

from .constant_modules import pilot
from .selecao import ROOT


ANDROID = ROOT / "src/subsystems/android"
CURSOR = ANDROID / "activity/authority/cursor.rs"


class CursorInterface(unittest.TestCase):
    def test_dispatch(self):
        pilot(f'#[path="{ANDROID}/binder/wire.rs"] mod wire;\n'
              f'#[path="{CURSOR}"] mod cursor;\n' + r'''
use crate::core::constants::android::binder::TYPE_FD;
use wire::{Reader, Writer};
mod platforms {
    pub mod table_query { pub enum Value { Null, Integer(i64), Real(f64), Text(String) } }
}
struct Call<'a> { node: u64, code: u32, parcel: &'a [u8], objects: &'a [u64] }
struct Parcel(Vec<u8>, Vec<u64>);
impl Parcel { fn new(data: Vec<u8>, objects: Vec<u64>) -> Self { Self(data, objects) } }
type Refusal = ();
fn unanswered(_: &str) {}
fn push_binder(_: &mut Writer, _: &mut Vec<u64>, _: u64) { unreachable!() }
const FIRST_FACADE_NODE: u64 = 1000;
const PING: u32 = 100;
const INTERFACE: u32 = 101;
const EX_SECURITY: i32 = -1;
const NAME: &str = "android.content.IBulkCursor";

fn dispatch(code: u32, parcel: &[u8]) -> Vec<u8> {
    let result = cursor::Cursors::default().answer(
        &Call { code, parcel, node: cursor::CURSOR_NODE, objects: &[] });
    assert!(result.1.is_empty());
    result.0
}

fn check(parcel: &[u8], accept: bool) {
    let mut observe = Reader::new(parcel);
    let mut strict = Reader::new(parcel);
    assert_eq!(observe.descriptor().is_ok_and(|s| s == NAME), accept);
    assert_eq!(strict.interface(NAME).is_ok(), accept);
    assert_eq!(strict.position(), observe.position());
    if accept {
        assert_eq!(strict.i32().unwrap(), 1234);
        assert_eq!(dispatch(5, parcel), [0; 8]);
        assert_eq!(dispatch(7, parcel), [0; 4]);
    } else {
        let mut refusal = Writer::default();
        refusal.i32(EX_SECURITY).string("cursor operation").i32(0);
        for code in [1, 2, 5, 7] {
            assert_eq!(dispatch(code, parcel), refusal.bytes);
        }
    }
}

fn main() {
    assert!(dispatch(PING, &[]).is_empty());
    assert_eq!(Reader::new(&dispatch(INTERFACE, &[])).string().unwrap(), NAME);
    let mut w = Writer::default();
    w.interface(NAME).i32(1234);
    check(&w.bytes, true);
    for end in 0..w.bytes.len() - 4 { check(&w.bytes[..end], false); }
    for name in ["android.content.IBulkCurso", "android.content.IBulkCursor2", ""] {
        check(&Writer::default().interface(name).bytes, false);
    }
    for (offset, field) in [
        (8, 0u32), (12, u32::MAX), (16, 0x006e_d800), (16, 0xd800_0058),
        (16 + 2 * NAME.len(), 1),
    ] {
        let mut damaged = w.bytes.clone();
        damaged[offset..offset+4].copy_from_slice(&field.to_le_bytes());
        check(&damaged, false);
    }
}
''')

    def test_route(self):
        answer = CURSOR.read_text().split("fn answer(", 1)[1].split("\n    }", 1)[0]
        self.assertIn("request.interface(DESCRIPTOR).is_err()", answer)
        self.assertNotIn("request.descriptor()", answer)
