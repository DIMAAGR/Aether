"""Projection of authenticated Binder references onto optional remote handles."""
import unittest

from .constant_modules import pilot
from .selecao import ROOT


WIRE = ROOT / "src/subsystems/android/binder/wire.rs"


class BinderHandle(unittest.TestCase):
    def test_references(self):
        pilot(f'#[path="{WIRE}"] mod wire;\n' + r'''
use crate::core::constants::android::binder::{TYPE_BINDER, TYPE_FD};
use std::io::ErrorKind::InvalidData;
use wire::{Binder, Reader, Writer};

fn check(bytes: &[u8], listed: &[u64], cursor: usize, expected: Result<Binder, std::io::ErrorKind>) {
    let mut direct = Reader::with_objects(bytes, listed);
    let mut optional = direct.clone();
    assert_eq!(direct.binder().map_err(|e| e.kind()), expected);
    let want = match expected {
        Ok(Binder::Handle(h)) => Ok(Some(h)),
        Ok(Binder::Null) => Ok(None),
        Ok(Binder::Local(_)) | Err(_) => Err(InvalidData),
    };
    assert_eq!(optional.nullable_handle().map_err(|e| e.kind()), want);
    for r in [direct, optional] {
        assert_eq!(r.position(), cursor as u64);
        assert_eq!(r.remaining(), bytes.len() - cursor);
    }
}

fn main() {
    let mut w = Writer::default();
    let mut offsets = vec![];
    w.handle(&mut offsets, 17);
    check(&w.bytes, &offsets, 28, Ok(Binder::Handle(17)));
    check(&w.bytes, &[], 0, Err(InvalidData));
    for n in 0..28 {
        check(&w.bytes[..n], &offsets, n / 4 * 4, Err(InvalidData));
    }
    w.bytes[8..12].copy_from_slice(&(-1i32).to_le_bytes());
    check(&w.bytes, &offsets, 28, Err(InvalidData));

    let mut null = Writer::default();
    null.null_binder();
    check(&null.bytes, &[0], 28, Ok(Binder::Null));
    check(&null.bytes, &[], 28, Ok(Binder::Null));
    for n in 0..28 {
        let cursor = [0, 4, 8, 16, 24].into_iter().filter(|&i| i <= n).last().unwrap();
        check(&null.bytes[..n], &[], cursor, Err(InvalidData));
    }
    for (kind, node, cookie, expected) in [
        (TYPE_BINDER, 76, 76, Ok(Binder::Local(76))),
        (TYPE_BINDER, 0, 76, Err(InvalidData)),
        (TYPE_BINDER, 76, 75, Err(InvalidData)),
        (TYPE_FD, 76, 76, Err(InvalidData)),
    ] {
        let mut pair = Writer::default();
        pair.i32(kind as i32).i32(0).i64(node).i64(cookie).i32(0);
        pair.handle(&mut vec![], 41);
        check(&pair.bytes, &[0, 28], 28, expected);
        check(&pair.bytes, &[28], 28, Err(InvalidData));
        let mut r = Reader::with_objects(&pair.bytes, &[0, 28]);
        assert_eq!(r.nullable_handle().unwrap_err().kind(), InvalidData);
        assert_eq!(r.nullable_handle().unwrap(), Some(41));
        assert!(r.is_empty());
    }
}
''')

    def test_projection(self):
        body = WIRE.read_text().split("fn nullable_handle(", 1)[1].split("\n    }", 1)[0]
        self.assertIn("self.binder()?", body)
        self.assertNotIn("starts_with", body)
