"""Check ownership, limits and error order at the property_info reader."""
import unittest

from .selecao import ROOT, function, pilot


class PropertyInfoRead(unittest.TestCase):
    def test_read(self):
        base = ROOT / "src/subsystems/android/properties"
        service = (base / "service.rs").read_text()
        reader = (base / "reader.rs").read_text()
        read = function(service, "read_info")
        self.assertIn("read_info(&mut file)?", service)
        self.assertIn("service::read_info(file)?", reader)
        for source in (reader, service):
            self.assertIn('open(&root, "property_info", false)?', source)
        pilot(r"""
use std::{io::{self, Read, ErrorKind}, sync::atomic::{AtomicBool, Ordering::*}};
const PROPERTY_INFO_LIMIT: u64 = 3;
static DROPPED: AtomicBool = AtomicBool::new(false);
struct Input(&'static [u8]);
impl Drop for Input {
    fn drop(&mut self) { DROPPED.store(true, SeqCst); }
}
impl Read for Input {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if self.0 == b"!" { return Err(ErrorKind::PermissionDenied.into()); }
        self.0.read(output)
    }
}
#[derive(Debug)]
struct PropertyInfo(Vec<u8>, bool);
impl PropertyInfo {
    fn new(bytes: Vec<u8>) -> io::Result<Self> {
        if bytes.is_empty() { return Err(ErrorKind::InvalidData.into()); }
        Ok(Self(bytes, DROPPED.load(SeqCst)))
    }
}
mod service {
    use super::*;
""" + read + r"""
}
fn main() {
    let owned = service::read_info(Input(b"abc!")).unwrap();
    assert_eq!(owned.0, b"abc");
    assert!(owned.1);
    DROPPED.store(false, SeqCst);
    let mut input = Input(b"xyz!");
    let borrowed = service::read_info(&mut input).unwrap();
    assert_eq!(borrowed.0, b"xyz");
    assert!(!borrowed.1);
    assert_eq!(input.0, b"!");
    assert_eq!(service::read_info(&mut input).unwrap_err().kind(), ErrorKind::PermissionDenied);
    assert!(!DROPPED.load(SeqCst));
    assert_eq!(service::read_info(Input(b"")).unwrap_err().kind(), ErrorKind::InvalidData);
    assert!(DROPPED.load(SeqCst));
}
""")
