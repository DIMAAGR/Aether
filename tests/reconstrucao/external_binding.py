"""AET-241. Exercise external admission ordering, regime and worker binding.

Production external.rs and Regime are compiled intact. The worker has a real
file and metadata. Stand-ins below model profile, signature, split, admission,
catalog, snapshot and digest outcomes, not Android validation or cryptography.
"""

import unittest

from .selecao import ROOT, pilot


def exercise(body):
    external = (ROOT / "src/core/app/activity/visual/external.rs").read_text()
    regime = (ROOT / "src/core/domain/regime.rs").read_text()
    pilot(BOUNDARIES + "\nmod core {\nuse crate::*;\npub mod regime {\n" + regime
          + "\n}\nuse regime::Regime;\npub mod app { pub use crate::admission_check; }\n"
          + "mod external {\n" + external + "\n}\npub fn run() -> io::Result<()> {\n"
          + "use external::*;\n" + body + "\nOk(())\n}\n}\nfn main() -> io::Result<()> { core::run() }\n")


class ExternalBinding(unittest.TestCase):
    def test_admission(self):
        exercise(r"""
let a = authenticate_with_digest(b"good", "ok")?;
assert_eq!(a.1, None);
expect("preflight install certificate inventory processes session catalog");
assert_eq!(authenticate_with_digest(b"good", "bad").unwrap_err().kind(), ErrorKind::Other);
expect("preflight");
assert_eq!(authenticate_with_digest(b"deny", "ok").unwrap_err().kind(), ErrorKind::PermissionDenied);
expect("preflight install");
for bytes in [b"scheme".as_slice(), b"signer", b"extra"] {
    assert_eq!(authenticate_with_digest(bytes, "ok").unwrap_err().kind(), ErrorKind::PermissionDenied);
    expect("preflight install certificate");
}
let parts = vec![(3, "valid".into()), (1, "valid".into())];
let (a, _) = authenticate_opening(b"good", "ok", parts)?;
assert_eq!(a.1, Some([3, 1]));
expect("opening splits certificate inventory processes session catalog");
assert_eq!(authenticate_opening(b"good", "bad", vec![]).unwrap_err().kind(), ErrorKind::InvalidData);
expect("opening");
assert_eq!(authenticate_opening(b"good", "ok", vec![(3, "invalid".into())]).unwrap_err().kind(),
           ErrorKind::PermissionDenied);
expect("opening splits");
assert_eq!(authenticate_opening(b"signer", "ok", vec![]).unwrap_err().kind(), ErrorKind::PermissionDenied);
expect("opening splits certificate");
assert_eq!(authenticate_with_digest(b"retired", "ok").unwrap_err().kind(), ErrorKind::Other);
expect("preflight install certificate inventory processes session catalog");
""")

    def test_regime(self):
        exercise(r"""
for mode in [Regime::QuickCore, Regime::Hybrid, Regime::SystemServer] {
    check_regime(AdmittedApp(false, None), mode)?;
    let result = check_regime(AdmittedApp(true, None), mode);
    if mode == Regime::QuickCore {
        result?;
    } else {
        let err = result.unwrap_err();
        assert_eq!(err.kind(), ErrorKind::Unsupported);
        assert_eq!(err.to_string(), "APK externo requer --regime quickcore neste build");
    }
}
expect("");
""")

    def test_worker(self):
        exercise(r"""
let open = || File::open("item");
fs::write("item", b"good")?;
assert_eq!(bind_installed_worker(File::open(".")?, "ok").unwrap_err().kind(), ErrorKind::InvalidData);
fs::hard_link("item", "second")?;
assert_eq!(bind_installed_worker(open()?, "ok").unwrap_err().kind(), ErrorKind::InvalidData);
fs::remove_file("second")?;
fs::write("item", [0; SOURCE_LIMIT as usize + 1])?;
assert_eq!(bind_installed_worker(open()?, "ok").unwrap_err().kind(), ErrorKind::InvalidData);
expect("");
fs::write("item", b"good")?;
assert_eq!(bind_installed_worker(open()?, "bad").unwrap_err().kind(), ErrorKind::PermissionDenied);
expect("snapshot bind.hash");
fs::write("item", b"broken")?;
assert_eq!(bind_installed_worker(open()?, "ok").unwrap_err().kind(), ErrorKind::Other);
expect("snapshot bind.hash bind.outline");
fs::write("item", b"unsigned")?;
assert_eq!(bind_installed_worker(open()?, "ok").unwrap_err().kind(), ErrorKind::PermissionDenied);
expect("snapshot bind.hash bind.outline bind.certificate certificate");
fs::write("item", [1; SOURCE_LIMIT as usize])?;
bind_installed_worker(open()?, "ok")?;
expect("snapshot bind.hash bind.outline bind.certificate certificate bind.identity inventory processes session catalog");
""")


BOUNDARIES = r"""
use std::{cell::RefCell, fs::{self, File}, io::{self, ErrorKind}, os::unix::fs::MetadataExt};
const SOURCE_LIMIT: u64 = 12;
thread_local! { static TRACE: RefCell<Vec<&'static str>> = RefCell::new(Vec::new()); }
fn mark(name: &'static str) { TRACE.with(|log| log.borrow_mut().push(name)); }
fn expect(events: &str) { TRACE.with(|log| assert_eq!(log.take().join(" "), events)); }
fn sha256_hex(bytes: &[u8]) -> String {
    assert!(!bytes.is_empty());
    "ok".into()
}
mod visual_request {
    use super::*;
    pub fn read_apk_snapshot(mut f: &File, meta: &fs::Metadata, stage: Option<&str>) -> io::Result<Vec<u8>> {
        mark("snapshot");
        assert_eq!(stage, Some("bind.read"));
        let mut bytes = vec![];
        io::Read::read_to_end(&mut f, &mut bytes)?;
        assert_eq!(bytes.len() as u64, meta.len());
        Ok(bytes)
    }
}
mod platforms {
    pub mod memory { pub mod file { pub type ReadOnlyMap = u8; } }
    pub mod stages {
        pub fn timed_bytes<T>(name: &'static str, size: u64, f: impl FnOnce() -> T) -> T {
            assert!(size > 0); crate::mark(name); f()
        }
        pub fn timed_result<T>(name: &'static str, _: u64, f: impl FnOnce() -> T) -> T {
            crate::mark(name); f()
        }
    }
}
mod signature {
    pub struct Scheme;
    impl Scheme { pub fn installed(&self) -> u8 { 2 } }
    pub struct VerifiedSignature { pub scheme: Scheme, pub signers: Vec<String> }
}
mod android {
    pub mod admission { pub type Split = u8; }
    pub mod package {
        use super::super::*;
        #[derive(Debug)]
        pub struct Outline { pub manifest: bool }
        pub trait Declares { fn manifest(&self) -> bool; }
        impl Declares for Outline { fn manifest(&self) -> bool { self.manifest } }
        pub fn outline(bytes: &[u8], digest: &str) -> Result<Outline, &'static str> {
            assert_eq!(digest, "ok");
            if bytes == b"broken" { Err("outline") } else { Ok(Outline { manifest: true }) }
        }
        pub mod app_info {
            pub fn declared_processes(active: bool) -> Result<bool, &'static str> {
                crate::mark("processes"); Ok(active)
            }
        }
        pub mod settings { pub mod initial {
            use std::io;
            pub fn certificate_metadata(bytes: &[u8]) -> io::Result<(u8, String)> {
                crate::mark("certificate");
                if bytes == b"unsigned" { return Err(io::ErrorKind::PermissionDenied.into()); }
                Ok((if bytes == b"scheme" { 1 } else { 2 },
                    if bytes == b"signer" { "other" } else { "leaf" }.into()))
            }
        } }
    }
}
pub mod admission_check {
    use super::{*, android::package::Outline, signature::*};
    pub struct Preflight { pub inventory: Outline, pub signature: VerifiedSignature, allowed: bool }
    fn profile(bytes: &[u8]) -> Preflight {
        let mut signers = vec!["leaf".into()];
        if bytes == b"extra" { signers.push("more".into()); }
        Preflight { inventory: Outline { manifest: bytes != b"retired" }, allowed: bytes != b"deny",
                    signature: VerifiedSignature { scheme: Scheme, signers } }
    }
    pub fn preflight_bytes_with_digest(bytes: &[u8], digest: &str) -> Result<Preflight, ((), &'static str)> {
        mark("preflight");
        if digest == "ok" { Ok(profile(bytes)) } else { Err(((), "digest")) }
    }
    pub fn install_profile(p: &Preflight) -> io::Result<()> {
        mark("install");
        if p.allowed { Ok(()) } else { Err(ErrorKind::PermissionDenied.into()) }
    }
    pub fn opening_profile(bytes: &[u8], digest: &str) -> io::Result<(Outline, VerifiedSignature)> {
        mark("opening");
        if digest != "ok" { return Err(ErrorKind::InvalidData.into()); }
        let p = profile(bytes);
        Ok((p.inventory, p.signature))
    }
}
mod splits {
    use super::*;
    pub struct Part { pub split: u8 }
    pub fn authenticate(_: &bool, signers: &[String], parts: Vec<(u8, String)>) -> io::Result<Vec<Part>> {
        mark("splits");
        assert_eq!(signers, ["leaf"]);
        parts.into_iter().map(|(split, s)| if s == "valid" { Ok(Part { split }) }
            else { Err(ErrorKind::PermissionDenied.into()) }).collect()
    }
}
struct PendingApp { digest: u8, package: u8, version: u8, launcher: u8, target_sdk: u8 }
impl PendingApp {
    fn from_inventory_for(_: &impl android::package::Declares, signer: Option<&str>) -> io::Result<Self> {
        mark("inventory");
        assert_eq!(signer, Some("leaf"));
        Ok(Self { digest: 1, package: 2, version: 3, launcher: 4, target_sdk: 5 })
    }
}
#[derive(Debug, Clone, Copy)]
struct AdmittedApp(bool, Option<[u8; 2]>);
impl AdmittedApp {
    fn external(&self) -> bool { self.0 }
    fn bind_session(d: u8, signer: String, p: u8, v: u8, l: u8, t: u8, active: bool, parts: Vec<u8>) -> io::Result<Self> {
        mark("session");
        assert_eq!((d, p, v, l, t, signer.as_str()), (1, 2, 3, 4, 5, "leaf"));
        let splits = if parts.is_empty() { None } else { Some(parts.try_into().unwrap()) };
        Ok(Self(active, splits))
    }
}
mod catalog {
    pub fn admit(app: crate::AdmittedApp, _: &impl crate::android::package::Declares) -> Result<(), &'static str> {
        crate::mark("catalog");
        if app.0 { Ok(()) } else { Err("retired") }
    }
}
"""
