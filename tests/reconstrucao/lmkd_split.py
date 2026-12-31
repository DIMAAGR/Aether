"""Synthetic process identities. No pressure monitor, process lookup or signal."""
import re
import unittest

from .constant_modules import pilot
from .selecao import ROOT, function

BASE = ROOT / "src/subsystems/android/lmkd"


def diagnostics():
    note = function((BASE.parent / "binder/refusal.rs").read_text(), "note")
    return ("mod android {pub mod binder {pub mod refusal {use std::{fmt,io::Write as _};\n"
            + note + "\n}}}\nuse android::binder::refusal::note;\n")


def source(name):
    return (BASE / (name + ".rs")).read_text().split("#[cfg(test)]")[0]


def method(module, name):
    body = source(module)
    return re.search(r"^    (?:pub\(super\) )?fn " + name + r"\b.*?^    }",
                     body, re.S | re.M).group().replace("pub(super) ", "")


def isolated(case):
    abi = (ROOT / "src/subsystems/guest_abi/mod.rs").read_text()
    page = next(line for line in abi.splitlines() if "const PAGE_SIZE:" in line)
    methods = "".join(method(module, name) + "\n" for module, name in [
        ("mod", "shared"), ("pressure", "choose"), ("clients", "prioritize"),
    ])
    identity = "".join(method("pressure", name) + "\n" for name in ("usage", "kill", "is_alive"))
    pressure = method("pressure", "pressure") + "\n" + method("pressure", "level")
    pilot(diagnostics() + r"""
use std::{io,sync::{Arc,Mutex,MutexGuard,atomic::{AtomicBool,AtomicUsize,Ordering::SeqCst}}};
mod subsystems {pub mod guest_abi {
""" + page + r"""
}}
mod platforms {
    pub mod memory_pressure {
        pub struct HostMemory{pub total:u64,pub free:u64,pub file_backed:u64}
        impl HostMemory{pub fn current()->std::io::Result<Self>{panic!("host read")}}
        #[derive(Clone,Copy)]
        pub enum PressureLevel{Normal,Warning,Critical}
        impl PressureLevel{pub fn current()->std::io::Result<Self>{panic!("not scripted")}}
    }
    pub mod process_identity{
        #[derive(Debug,Clone,Copy,PartialEq,Default)]
        pub struct Usage{pub footprint:u64,pub faults:u64,pub pageins:u64,pub resident:u64,pub start_ns:u64}
        pub struct ProcessIdentity;
        impl ProcessIdentity{
            pub fn usage(&self)->std::io::Result<Usage>{Ok(Usage{footprint:42,..Usage::default()})}
            pub fn kill(&self)->std::io::Result<()>{crate::KILLS.fetch_add(1,crate::SeqCst);Ok(())}
            pub fn is_alive(&self)->bool{crate::LIVE.load(crate::SeqCst)}
        }
    }
}
mod settings {pub struct Settings{pub medium:i32,pub critical:i32,pub kill_heaviest:bool,pub use_minfree:bool}}
mod registry{
""" + source("registry") + "\n}\nmod policy{\n" + source("policy") + "\n}\nmod protocol{\n" + source("protocol") + r"""
}
use settings::Settings;
use platforms::{memory_pressure::{PressureLevel,HostMemory},process_identity::ProcessIdentity};
use protocol::{Priority,Request};
use policy::{Budget,Pressure};
use registry::{Process,Registry,Kill};
static KILLS:AtomicUsize=AtomicUsize::new(0);
static LIVE:AtomicBool=AtomicBool::new(true);
static CALLS:AtomicUsize=AtomicUsize::new(0);
struct Admitted{identity:ProcessIdentity,name:String,ended:Arc<()>}
struct Admission{identity:ProcessIdentity,name:String,ended:()}
struct Domain(Arc<Mutex<Shared>>);
impl Domain {
    fn admit_process(&self,pid:i32)->io::Result<Admission>{
        assert!(self.0.try_lock().is_ok(),"admission while holding registry");
        CALLS.fetch_add(1,SeqCst);
        if pid!=7{return Err(io::ErrorKind::PermissionDenied.into())}
        Ok(Admission{identity:ProcessIdentity,name:String::new(),ended:()})
    }
}
struct Shared{registry:Registry<Admitted>,budget:Budget,scripted:Option<PressureLevel>}
struct Service{domain:Domain,shared:Arc<Mutex<Shared>>,settings:Settings,targets:Vec<(i32,i32)>}
impl Process for Admitted{
""" + identity + "\n}\nimpl Shared{\n" + pressure + "\n}\nimpl Service{\n" + methods + r"""
}
fn priority(pid:i32,uid:i32,adj:i32)->Priority{
    let packet=[1,pid,uid,adj].into_iter().flat_map(i32::to_be_bytes).collect::<Vec<_>>();
    let Some(Request::Priorities(p))=Request::parse(&packet) else {panic!()};
    p[0]
}
fn main(){
    let shared=Arc::new(Mutex::new(Shared{
        registry:Registry::default(),scripted:Some(PressureLevel::Warning),
        budget:Budget{floor:0,limit:1000,min_reclaim:42},
    }));
    let mut service=Service{domain:Domain(shared.clone()),shared,targets:vec![(2,700),(9,900)],
        settings:Settings{medium:900,critical:100,kill_heaviest:false,use_minfree:true}};
""" + case + "\n}")


class LmkdSplit(unittest.TestCase):
    def test_distribution(self):
        root = source("mod")
        for module, methods in [
            ("supervision", ("serve", "run", "forget_the_dead")),
            ("pressure", ("usage", "bite", "relieve", "choose", "notify")),
            ("clients", ("accept", "command", "prioritize", "drop_client")),
        ]:
            self.assertIn(f"mod {module};", root)
            body = source(module)
            for name in methods:
                pattern = rf"\bfn {name}\b"
                self.assertRegex(body, pattern)
                self.assertNotRegex(root, pattern)
            self.assertNotIn("::linux", body)
            self.assertEqual(body.count("guest_abi::PAGE_SIZE"), int(module == "pressure"))
        self.assertNotIn("guest_abi::PAGE_SIZE", root)
        self.assertIn("pub use supervision::serve;", root)
        self.assertIn("pub use policy::Budget;", root)
        self.assertIn("pub struct Config", root)

    def test_pages(self):
        isolated(r"""
    service.prioritize(priority(7,81,800),11);
    let mut memory=HostMemory{total:1<<30,free:16384,file_backed:32768};
    assert!(service.choose(&memory).is_none(),"file pages dominate");
    memory.file_backed=0;
    let control=policy::min_adj(&service.settings,&service.targets,Pressure::Medium,&memory,4096);
    assert_eq!(control,Some(900));
    service.shared().budget.min_reclaim=43;
    assert!(service.choose(&memory).is_none(),"below reclaim floor");
    service.shared().budget.min_reclaim=42;
    let (cut,kill)=service.choose(&memory).unwrap();
    assert_eq!((cut,kill.pid,kill.uid,kill.adj),(700,7,81,800));
    assert_eq!(KILLS.load(SeqCst),1);
    assert!(service.choose(&memory).is_none());
""")

    def test_claims(self):
        isolated(r"""
    service.prioritize(priority(7,81,1001),11);
    assert_eq!(CALLS.load(SeqCst),0);
    service.prioritize(priority(8,81,700),11);
    assert!(service.shared().registry.is_empty());
    service.prioritize(priority(7,81,700),11);
    service.prioritize(priority(7,99,750),11);
    service.prioritize(priority(7,99,900),12);
    assert_eq!(CALLS.load(SeqCst),2);
    assert_eq!(service.shared().registry.footprint(751),0);
    assert_eq!(service.shared().registry.footprint(750),42);
    service.shared().registry.release_claims(11);
    service.prioritize(priority(7,99,800),12);
    assert_eq!(CALLS.load(SeqCst),2);
    assert_eq!(service.shared().registry.footprint(800),42);
    LIVE.store(false,SeqCst);
    service.prioritize(priority(7,99,810),12);
    assert_eq!(CALLS.load(SeqCst),3,"dead identity must be admitted again");
    assert_eq!(KILLS.load(SeqCst),0);
""")
