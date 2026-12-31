"""Presence, parsing and identity of Android metadata on a pinned inode."""
import unittest

from .constant_modules import pilot
from .selecao import ROOT, function


class InodeIdentity(unittest.TestCase):
    def test_metadata(self):
        source = (ROOT / "src/subsystems/android/inode.rs").read_text()
        identity = source[source.index("#[derive(Clone, Debug, PartialEq)]"):
                          source.index("    pub(crate) fn of_entry(")]
        # Inject only the host attribute read. Android decisions use the real methods.
        pilot(r"""
use std::{fs::File, io::{self, ErrorKind}};
use crate::core::constants::android::storage::INODE_ATTRIBUTE as ATTRIBUTE;
mod private_files {
    use super::*;
    pub static VALUE:std::sync::Mutex<io::Result<Option<Vec<u8>>>>=std::sync::Mutex::new(Ok(None));
    pub fn attribute(_: &File, name:&std::ffi::CStr)->io::Result<Option<Vec<u8>>> {
        assert_eq!(name,c"aether.android.inode");
        VALUE.lock().unwrap().as_ref().cloned().map_err(|e|e.kind().into())
    }
}
fn set(value:&[u8]) {
    *private_files::VALUE.lock().unwrap()=Ok(Some(value.to_vec()));
}
""" + function(source, "has_guest_metadata") + "\n" + identity + "}\n" + r"""
fn main() {
    let file=File::open("/dev/null").unwrap();
    let expected=Identity{uid:7,gid:8,mode:0o2770,label:"u:object_r:app_data_file:s0".into()};
    assert!(!has_guest_metadata(&file).unwrap());
    assert_eq!(expected.verify(&file).unwrap_err().kind(),ErrorKind::InvalidData);
    for bad in [b"".as_slice(),b"7 8 2780 label",b"7 8 2770 label extra",
                b"7 8 2770",b"7 8 2770 \xff",b"4294967296 8 2770 label"] {
        set(bad);
        assert!(has_guest_metadata(&file).unwrap());
        assert_eq!(expected.verify(&file).unwrap_err().kind(),ErrorKind::InvalidData);
        assert_eq!(Identity::of(&file).unwrap_err().kind(),ErrorKind::InvalidData);
    }
    set(b"7 8 2770 u:object_r:app_data_file:s0");
    assert_eq!(Identity::of(&file).unwrap(),expected);
    expected.verify(&file).unwrap();
    for other in ["6 8 2770 u:object_r:app_data_file:s0","7 9 2770 u:object_r:app_data_file:s0",
                  "7 8 770 u:object_r:app_data_file:s0","7 8 2770 another"] {
        set(other.as_bytes());
        assert_eq!(expected.verify(&file).unwrap_err().kind(),ErrorKind::PermissionDenied);
    }
    *private_files::VALUE.lock().unwrap()=Err(ErrorKind::Interrupted.into());
    assert_eq!(has_guest_metadata(&file).unwrap_err().kind(),ErrorKind::Interrupted);
    assert_eq!(expected.verify(&file).unwrap_err().kind(),ErrorKind::Interrupted);
}
""")
