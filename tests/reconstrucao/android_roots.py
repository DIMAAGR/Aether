"""Exercise trust-bundle delivery before the session snapshot opens its destination."""
import unittest

from .selecao import ROOT, function, pilot


class AndroidRoots(unittest.TestCase):
    def test_delivery(self):
        source = (ROOT / "src/subsystems/android/netd/certificates.rs").read_text()
        roots = function(source, "roots")
        self.assertIn("crate::platforms::trust_store::system_roots_pem()?", roots)
        self.assertNotIn("std::fs", roots)
        snapshot = (ROOT / "src/core/app/activity/app_snapshot.rs").read_text()
        publish = function(snapshot, "add_trusted_roots")
        # Keep the production prefix intact and stop at the first destination access.
        prefix = publish[:publish.index("let out = private_files::open_directory")]
        self.assertIn("let roots = roots()?;", prefix)
        pilot(r"""
use std::{io, path::Path, sync::atomic::{AtomicUsize, Ordering::Relaxed}};
static READS: AtomicUsize = AtomicUsize::new(0);
mod platforms { pub mod trust_store {
    use super::super::*;
    pub fn system_roots_pem() -> io::Result<String> {
        match READS.fetch_add(1, Relaxed) {
            0 => Err(io::Error::from_raw_os_error(13)),
            1 => Ok("bad bundle".into()),
            2 => Ok("exact input\r\n".into()),
            _ => panic!("unexpected second source"),
        }
    }
}}
mod android { pub mod netd { pub mod certificates {
    use std::io;
    pub const DIRECTORY: &str = "fixture";
    pub const SYSTEM_DIRECTORY: &str = "alias";
    fn named(bundle: &str) -> io::Result<Vec<(String,String)>> {
        match bundle {
            "bad bundle" => Err(io::ErrorKind::InvalidData.into()),
            "exact input\r\n" => Ok(vec![("row".into(), bundle.into())]),
            _ => panic!("changed bundle"),
        }
    }
""" + roots + r"""
}}}
mod snapshot {
    use super::*;
""" + prefix + r"""
    panic!("destination reached after a failure")
    }
}
fn main() {
    let unused = Path::new("unused");
    assert_eq!(snapshot::add_trusted_roots(unused).unwrap_err().raw_os_error(), Some(13));
    assert_eq!(READS.load(Relaxed), 1);
    assert_eq!(snapshot::add_trusted_roots(unused).unwrap_err().kind(), io::ErrorKind::InvalidData);
    assert_eq!(android::netd::certificates::roots().unwrap(),
               vec![(String::from("row"), String::from("exact input\r\n"))]);
    assert_eq!(READS.load(Relaxed), 3);
}
""")
