"""AET-249. Count actual decoder visits and first-use index probes."""
import unittest

from .selecao import ROOT, pilot


def observe(case):
    directory = ROOT / "src/subsystems/android/binder"

    def source(name):
        return (directory / (name + ".rs")).read_text().split("#[cfg(test)]\nmod tests")[0]

    domain = source("domain/request")
    start = domain.index("        let lookup =", domain.index("let offer = if packages"))
    end = domain.index("        if let Some(capture)", start)
    wire = source("wire")
    marker = "fn nullable_utf16(&mut self) -> io::Result<Option<&'a [u8]>> {"
    assert wire.count(marker) == 1
    wire = wire.replace(marker, marker + " super::READ.fetch_add(1,super::Relaxed);")
    trace = source("first_use").replace("#[cfg(test)]\n    pub(super) fn dispatched(", "pub(super) fn dispatched(")
    trace = trace.replace("self.origin.elapsed()", "{super::CLOCK.fetch_add(1,super::Relaxed); self.origin.elapsed()}")
    # Count successful and failed key searches, not comparisons within a B-tree.
    for access in ("state.offered.contains_key(&(target, binder))",
                   "&state.offered[&(target, binder)]",
                   "offered.get(&(target, binder))"):
        if access in trace:
            trace = trace.replace(access, "({ super::PROBE.fetch_add(1,super::Relaxed); " + access + " })")
    predicate = "(owner, node) != (publisher, id)"
    assert trace.count(predicate) == 1
    trace = trace.replace(predicate, "{super::VISIT.fetch_add(1,super::Relaxed);" + predicate + "}")
    pilot(r"""
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static READ:AtomicUsize=AtomicUsize::new(0);
static CLOCK:AtomicUsize=AtomicUsize::new(0);
static VISIT:AtomicUsize=AtomicUsize::new(0);
static PROBE:AtomicUsize=AtomicUsize::new(0);
const TYPE_FD:u32=0x6664_2a85;
mod wire {
""" + wire + r"""
}
mod parcel { pub const ONE_WAY:u32=1; pub struct Object; }
#[derive(Clone,Copy)]
enum FixturePrincipal { ServiceManager, SystemServer, SurfaceFlinger }
use FixturePrincipal::*;
impl FixturePrincipal {
    fn name(self)->&'static str {match self {
        ServiceManager=>"manager", SystemServer=>"system", SurfaceFlinger=>"display"
    }}
}
struct Parcel { bytes:Vec<u8>, offsets:Vec<u64> }
mod offers {
    pub struct Offer {
        pub owner:(u32,super::FixturePrincipal),pub name:String,pub binder:u64
    }
}
mod first_use {
""" + trace + r"""
}
mod transaction_count {
""" + source("transaction_count") + r"""
}
use transaction_count::TransactionCount;
use first_use::FirstUse;
mod domain {
use super::*;
struct Side { principal:FixturePrincipal }
struct Reply { lookup:Option<String> }
pub struct Broker {
    pub transactions:Option<Box<TransactionCount>>,
    pub first_use:Option<Box<FirstUse>>,
}
impl Broker {
    pub fn run(&self,principal:FixturePrincipal,code:u32,parcel:Parcel)
        -> (Option<&'static str>,Option<String>,usize) {
        let mut source=Reply {lookup:None};
        let target=Side{principal};
        let endpoint=Side{principal:SystemServer};
        let flags=0;
        READ.store(0,Relaxed);
""" + domain[start:end] + r"""
        (lookup,source.lookup,READ.load(Relaxed))
    }
}
}
fn broker(first:bool,count:bool)->domain::Broker {
    domain::Broker{transactions:count.then(Box::default),first_use:first.then(||FirstUse::new(None))}
}
fn request(name:&str)->Parcel {
    let mut writer=wire::Writer::default();
    writer.interface("android.os.IServiceManager").string(name);
    Parcel{bytes:writer.bytes,offsets:vec![]}
}
fn main(){
""" + case + "\n}")


class BinderObservation(unittest.TestCase):
    def test_budget(self):
        observe(r"""
for (first,count,reads) in [(false,false,0),(false,true,2),(true,false,2),(true,true,2)] {
    let mut b=broker(first,count);
    for code in [1,2] {
        let (interest,key,n)=b.run(ServiceManager,code,request("audio"));
        assert_eq!(interest,first.then_some("audio"));
        assert_eq!(key,count.then(||"audio".into()));
        assert_eq!(n,reads,"first={first} count={count}");
    }
    if let Some(count)=&mut b.transactions {
        let mut out=Vec::new();
        count.report(&mut out).unwrap();
        assert!(String::from_utf8(out).unwrap().ends_with("binder-count-end keys=2 absent=0\n"));
    }
}
""")

    def test_boundaries(self):
        observe(r"""
let mut b=broker(true,true);
for (service,expected) in [("unknown", "unknown"),("name with space","<other>")] {
    let (i,k,_)=b.run(ServiceManager,1,request(service));
    assert_eq!((i,k.as_deref()),(None,Some(expected)));
}
let (i,k,_)=b.run(ServiceManager,1,request("android.system.keystore2.IKeystoreService/default"));
assert_eq!((i,k.as_deref()),(Some("keystore"),Some("android.system.keystore2.IKeystoreService/default")));
for mode in 0..6 {
    let mut p=request("power");
    let mut target=ServiceManager;
    let mut code=2;
    match mode {0=>p.offsets.push(0),1=>p.bytes.push(0),2=>p.bytes.resize(516,0),
                3=>p.bytes[8]=0,4=>target=SystemServer,_=>code=3}
    let (i,k,_)=b.run(target,code,p);
    assert_eq!((i,k.as_deref()),(None,(mode<3).then_some("power")));
}
for code in 4..4103 { b.run(SystemServer,code,request("audio")); }
let (i,k,n)=b.run(ServiceManager,2,request("display"));
assert_eq!((i,k.as_deref()),(Some("display"),Some("display")));
assert!(b.transactions.as_mut().unwrap().report(Vec::new()).is_err());
assert_eq!(n,2);
let mut count=TransactionCount::default();
for n in 0..4096 { count.absent(SystemServer,format!("name{n}")); }
count.absent(SystemServer,"name0".into());
let mut report=Vec::new();
count.report(&mut report).unwrap();
assert!(String::from_utf8(report).unwrap().contains("name=name0 n=2\n"));
count.absent(SystemServer,"another".into());
assert!(count.report(Vec::new()).is_err());
""")

    def test_index(self):
        observe(r"""
let path="trace";
let mut t=FirstUse::new(Some(std::fs::File::create(path).unwrap()));
let a=(7,SystemServer);
let b=(7,SurfaceFlinger);
let offer=|owner,name:&str| t.dispatched(owner,(8,ServiceManager),0,3,
    Some(offers::Offer{owner,binder:1,name:name.into()}),None);
offer(a,"audio");
t.dispatched(b,a,1,4,None,None);
let probes=PROBE.swap(0,Relaxed);
offer(b,"window");
let visits=VISIT.swap(0,Relaxed);
t.dispatched(a,b,1,4,None,None);
offer(b,"window");
t.dispatched(a,b,1,4,None,None);
t.dispatched(b,a,1,4,None,None);
drop(t.finish().unwrap());
let out=std::fs::read_to_string(path).unwrap();
assert_eq!(out.matches("binder-offer ").count(),3);
assert_eq!(out.matches("name=window code=4").count(),2);
assert_eq!(out.matches("name=audio code=4").count(),1);
assert_eq!((probes,visits),(1,0));
// Three offers, three uses and one incomplete observation are timed.
// The terminal count is a boundary and must not touch the clock.
assert_eq!(CLOCK.load(Relaxed),7);
assert_eq!(out.lines().filter(|line|line.contains(" us=")).count(),7);
assert_eq!(out.lines().count(),8);
assert_eq!(out.lines().last(),Some("binder-release-end offers=3 confirmed=0"));
""")
