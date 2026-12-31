"""Measure catalog work in an isolated copy of admission, with session support."""
import json
import unittest

from .selecao import ROOT, pilot
from .shared_hex import hex_functions


def check(body):
    android = ROOT / "src/subsystems/android"
    root = android / "admission"
    source = (root / "mod.rs").read_text().split("#[cfg(test)]\nmod tests")[0]
    for name in ("digest", "registry"):
        child = (root / f"{name}.rs").read_text()
        source = source.replace(f"mod {name};", f"mod {name} {{\n{child}\n}}")
    source = source.replace("#[cfg(test)]\nuse registry::parse;", "use registry::parse;")
    # Keep include_str! bound to the same files in a temporary rustc project.
    source = source.replace('include_str!("', 'include_str!("' + str(root) + '/')
    source = source.replace('#[cfg(feature = "keystore")]', '#[cfg(all())]')
    entry = "fn registry() -> &'static [Row] {"
    assert source.count(entry) == 1
    source = source.replace(entry, entry + " crate::VISITS.fetch_add(1,crate::Relaxed);")
    core = ROOT / "src/core"
    owners = f"""
mod core {{
    pub mod constants {{ pub mod android {{
        #[path="{core}/constants/android/identity.rs"] pub mod identity;
        #[path="{core}/constants/android/probe.rs"] pub mod probe;
        #[path="{core}/constants/android/selinux.rs"] pub mod selinux;
    }} }}
}}
"""
    pilot(owners + "#[path=" + json.dumps(str(android / "visual_fixture.rs")) + "] mod visual_fixture;\n" + r"""
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static PREFIXES:AtomicUsize=AtomicUsize::new(0);
static VISITS:AtomicUsize=AtomicUsize::new(0);
// No APK-set hashing is part of catalog lookup.
mod shared {pub mod algorithms {pub mod digest {
""" + hex_functions() + r"""
    pub fn sha256_hex(_:&[u8])->String {unreachable!()}
}}}
macro_rules! format {
    ($($args:tt)*) => {{
        let value=std::format!($($args)*);
        if value.ends_with(".apk ") {crate::PREFIXES.fetch_add(1,crate::Relaxed);}
        value
    }}
}
mod admission {
""" + source + r"""
pub(super) fn run(){
    use super::*;
""" + body + r"""
}
}
fn main(){admission::run()}
""")


class AdmissionCost(unittest.TestCase):
    def test_pin_prefix(self):
        check(r"""
    let rows=parse(SIGNED,VERIFIED,"").unwrap();
    let prefixes=PREFIXES.load(Relaxed);
    eprintln!("fixtures {}, prefixes {prefixes}",rows.len());
    assert_eq!(rows.len(),VisualFixture::ALL.len());
    assert!(prefixes<=rows.len());
""")

    def test_registry_visits(self):
        check(r"""
    let rows=registry();
    let mut visits=vec![];
    let mut record=||visits.push(VISITS.swap(0,Relaxed));
    VISITS.store(0,Relaxed);
    for i in [0,rows.len()-1] {
        assert_eq!(AdmittedApp::from_digest(&rows[i].digest),Some(AdmittedApp(i as u8)));
        record();
        assert!(AdmittedApp::visual_package(&rows[i].package));
        record();
    }
    assert_eq!(AdmittedApp::from_digest(""),None);
    record();
    assert!(!AdmittedApp::visual_package(""));
    record();
    for f in VisualFixture::ALL {
        let index=rows.iter().position(|r|r.fixture==Some(f)).unwrap();
        assert_eq!(f.app(),AdmittedApp(index as u8));
        record();
    }
    eprintln!("registry calls {visits:?}");
    assert!(visits.iter().all(|v|*v==1));
""")

    def test_identity_boundaries(self):
        check(r"""
    let reordered=VERIFIED.lines().rev().collect::<Vec<_>>().join("\n");
    let rows=parse(SIGNED,&reordered,"").unwrap();
    assert_eq!(rows,parse(SIGNED,VERIFIED,"").unwrap());
    let first=SIGNED.lines().next().unwrap();
    let (_,file)=first.split_once("  ").unwrap();
    let pin=VERIFIED.lines().find(|l|l.contains(file)).unwrap();
    let duplicate=format!("{reordered}\n{pin}");
    assert_eq!(parse(SIGNED,&duplicate,"").unwrap_err(),format!("{file} pinned twice"));
    let missing=VERIFIED.replace(pin,"");
    assert_eq!(parse(SIGNED,&missing,"").unwrap_err(),format!("{file} without a signer pin"));
    let extra=format!("{reordered}\nunknown");
    assert_eq!(parse(SIGNED,&extra,"").unwrap_err(),"verified.lock pins an unsigned fixture");
    let before=AdmittedApp::all().collect::<Vec<_>>();
    for (i,row) in rows.iter().enumerate() {
        assert_eq!(row.fixture.unwrap().app().tag(),i as u64+2);
        assert_eq!(AdmittedApp::for_process_digest(&row.digest),Some(before[i]));
    }
    let digest="a".repeat(64);
    let bind=|hash:&str,version:i64| AdmittedApp::bind_session(hash.into(),"b".repeat(64),
        "org.example.app".into(),version,"org.example.app.Main".into(),35,
        vec!["org.example.app".into()],vec![]);
    assert!(bind(&rows[0].digest,1).is_err());
    let app=bind(&digest,1).unwrap();
    assert_eq!(app,bind(&digest,1).unwrap());
    assert!(bind(&digest,2).is_err());
    assert!(bind(&"c".repeat(64),1).is_err());
    assert!(app.external());
    assert_eq!(app.tag(),66);
    assert_eq!(AdmittedApp::all().collect::<Vec<_>>(),before);
    assert_eq!(AdmittedApp::from_digest(&digest),None);
    VISITS.store(0,Relaxed);
    assert!(AdmittedApp::visual_package("org.example.app"));
    assert_eq!(AdmittedApp::for_process_digest(&digest),Some(app));
    assert_eq!(VISITS.load(Relaxed),0);
""")
