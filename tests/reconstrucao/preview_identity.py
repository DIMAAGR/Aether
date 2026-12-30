"""Count signature copies in the real preview decision with synthetic inspections."""

import unittest

from .container_source import BASE
from .selecao import ROOT, pilot


class PreviewIdentity(unittest.TestCase):
    def test_preserve_signature(self):
        admission = (ROOT / "src/core/app/admission_check.rs").read_text()
        approval = (BASE / "approval.rs").read_text()
        wrapper = admission[admission.index("pub(super) fn verified_profile("):
                            admission.index("/// The checks of an opening")]
        checks = admission[admission.index("fn verified_profile_with_digest("):
                           admission.index("/// Additional constraints of the stopped")]
        decision = approval[approval.index("    let permissions ="):
                            approval.index("    let existing =")]
        pilot(r'''
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
static CLONES: AtomicUsize = AtomicUsize::new(0);
static READS: AtomicUsize = AtomicUsize::new(0);
mod signature {
    pub struct VerifiedSignature { pub sha256: String }
    impl Clone for VerifiedSignature {
        fn clone(&self) -> Self {
            super::CLONES.fetch_add(1, super::Relaxed);
            Self { sha256: self.sha256.clone() }
        }
    }
}
use signature::VerifiedSignature;
struct Manifest;
impl Manifest { fn declared_permission_names(&self) -> [&'static str; 1] { ["example"] } }
struct Inventory { manifest: Manifest, sha256: String }
struct Preflight { signature: VerifiedSignature, registered: bool, incompatibilities: Vec<String> }
#[derive(Debug, PartialEq)]
enum FailureClass { Rejected, Host }
mod platforms { pub mod stages {
    pub fn timed_bytes<T>(label: &str, size: u64, f: impl FnOnce() -> T) -> T {
        assert_eq!((label, size), ("select.inspect", 1));
        f()
    }
}}
mod doctor {
    use super::*;
    pub struct Finding;
    pub fn check_bytes_with_digest(b: &[u8], digest: Option<&str>)
        -> Result<(Inventory, Vec<Finding>), &'static str> {
        READS.fetch_add(1, Relaxed);
        assert_eq!(digest, (b == [6]).then_some("original"));
        if b == [2] { return Err("inspection"); }
        let sha256 = if b == [3] { "different" } else { "original" }.into();
        Ok((Inventory { manifest: Manifest, sha256 }, if b == [4] { vec![Finding] } else { vec![] }))
    }
}
fn report(_: Inventory, checks: Vec<doctor::Finding>, signature: VerifiedSignature) -> Preflight {
    Preflight { signature, registered: checks.is_empty(),
        incompatibilities: checks.iter().map(|_| String::from("unsupported")).collect() }
}
mod admission_check {
use super::*;
''' + wrapper + checks + r'''
pub fn check_precomputed() {
    let report = verified_profile_with_digest(&[6], signed(), Some("original")).unwrap();
    assert!(report.registered);
    let other = VerifiedSignature { sha256: "other".into() };
    let err = verified_profile_with_digest(&[6], other, Some("original")).err().unwrap();
    assert_eq!(err.0, FailureClass::Host);
}
}
fn signed() -> VerifiedSignature { VerifiedSignature { sha256: "original".into() } }
fn preview(mode: u8) {
    let inventory = Inventory { manifest: Manifest, sha256: "original".into() };
    let signature = (mode != 0).then(signed);
    let ptr = signature.as_ref().map(|s| s.sha256.as_ptr());
    let bytes = [mode];
    let missing = (mode == 5).then_some("split");
    let reads = READS.load(Relaxed);
''' + decision + r'''
    assert_eq!(permissions, ["example"]);
    assert_eq!(READS.load(Relaxed) - reads, usize::from(mode != 0));
    assert_eq!(signature.as_ref().map(|s| s.sha256.as_ptr()), ptr);
    assert_eq!(registered, matches!(mode, 1 | 5));
    match mode {
        0 => assert!(incompatibilities[0].contains("v1")),
        1 => assert!(incompatibilities.is_empty()),
        2 => assert_eq!(incompatibilities, ["inspection"]),
        3 => assert!(incompatibilities[0].contains("divergentes")),
        4 => assert_eq!(incompatibilities, ["unsupported"]),
        5 => assert_eq!(incompatibilities, ["split"]),
        _ => unreachable!(),
    }
}
fn main() {
    for mode in 0..=5 { preview(mode); }
    for (mode, expected) in [(2, FailureClass::Rejected), (3, FailureClass::Host)] {
        assert_eq!(admission_check::verified_profile(&[mode], signed()).err().unwrap().0, expected);
    }
    admission_check::check_precomputed();
    assert_eq!(CLONES.load(Relaxed), 0);
}
''')
