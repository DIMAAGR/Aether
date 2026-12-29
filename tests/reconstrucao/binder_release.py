"""AET-165. Translated objects, posts and final ownership in an isolated broker."""
import unittest

from .selecao import ROOT, pilot


def exercise(case):
    directory = ROOT / "src/subsystems/android/binder"

    def source(name):
        return (directory / (name + ".rs")).read_text().split("#[cfg(test)]\nmod tests")[0]

    domain = source("domain")
    begin = domain.index("        let packages =", domain.index("    pub(super) fn send_call("))
    body = domain[begin:domain.index("    pub(super) fn send_reply(", begin)]
    body = body[:body.index("        if let Some(capture)")] + body[body.index("        let sender ="):]
    parcel = source("parcel").split("pub(crate) const STATUS_CODE:")[0]
    pilot(r"""
use std::{io,fs::{self,File},sync::{Arc,Weak,Mutex}};
mod platforms {
    pub mod unix_rights {}
    pub mod fd_events {
        use std::{io,os::fd::{BorrowedFd,OwnedFd}};
        pub fn read_marker(_:BorrowedFd)->io::Result<()>{unreachable!()}
        pub fn write_marker(_:BorrowedFd)->io::Result<()>{unreachable!()}
        pub fn pipe(_:bool)->io::Result<[OwnedFd;2]>{unreachable!()}
    }
    pub mod memory {pub mod file {
        pub fn readonly_shm(_:&std::fs::File,_:u64)->std::io::Result<bool>{unreachable!()}
    }}
}
const RECEIVER_BYTES:usize=1024*1024-32768;
#[derive(Clone,Copy)]struct ContextNode {cookie:u64,binder:u64,flags:u32}
#[derive(Clone,Copy)]enum FixturePrincipal{SystemServer,SurfaceFlinger,ServiceManager,HostedActivity(u8)}
use FixturePrincipal::*;
impl FixturePrincipal {
    fn name(self)->&'static str{match self{
        ServiceManager=>"manager",SystemServer=>"system",SurfaceFlinger=>"display",_=>"activity"
    }}
}
use parcel::{Parcel,TYPE_FD,Endpoint,Caller,Message,Incoming,FLAT_BINDER_FLAG_ACCEPTS_FDS};
use offers::{Offer,PackageOffers};
use first_use::FirstUse;
use transaction_count::TransactionCount;
""" + "".join("mod "+m+" {\n"+(parcel if m == "parcel" else source(m))+"\n}\n"
              for m in ("node_refs","wire","parcel","offers","first_use","transaction_count")) + r"""
struct Policy(bool);
impl Policy{
    fn fd_use(&self,_:FixturePrincipal,_:FixturePrincipal)->io::Result<bool>{unreachable!()}
    fn binder_transfer(&self,_:FixturePrincipal,_:FixturePrincipal)->io::Result<bool>{Ok(self.0)}
}
struct Broker{
    package_offers:Option<Mutex<PackageOffers>>,
    first_use:Option<Box<FirstUse>>,
    transactions:Option<Box<TransactionCount>>,
}
mod domain {
use super::*;
use io::ErrorKind;
impl Broker{
    pub fn send(&self,sender:&Arc<Endpoint>,target:&Arc<Endpoint>,mut parcel:Parcel,
                allow:bool)->io::Result<Arc<Endpoint>>{
        let mut source=Caller{endpoint:sender.clone(),tid:7,transaction:Weak::new(),
             profile_request:false,settings_read:false,window_add:false,provider_file:false,
             allocate_graphics:false,lookup:None,capture:None};
        let endpoint=&source.endpoint;
        let node=ContextNode{binder:1,cookie:0,flags:0};
        let target=target.clone();
        let parent:Option<&Caller>=None;
        let policy=Policy(allow);
        let code=3;
        let flags=0;
""" + body + r"""
}}
fn output(path:&str)->Broker {
    Broker { package_offers:None,transactions:None,
             first_use:(!path.is_empty()).then(||FirstUse::new(Some(File::create(path).unwrap()))) }
}
fn finish(mut b:Broker,path:&str)->String {
    let trace=b.first_use.as_mut().unwrap();
    drop(trace.finish().unwrap());
    assert!(trace.finish().unwrap().is_none());
    fs::read_to_string(path).unwrap()
}
fn local(name:&str,id:u64)->Parcel{
    let mut w=wire::Writer::default();
    w.interface("android.os.IServiceManager").string(name);
    let offset=w.bytes.len() as u64;
    w.i32(0x73622a85).i32(0).i64(id as i64).i64(0);
    Parcel::new(w.bytes,vec![offset])
}
fn close(e:&Arc<Endpoint>){
    drop(e.drain(true));
    e.revoke_exports();
}
fn peers()->(Arc<Endpoint>,Arc<Endpoint>){
    (Endpoint::new(32,SystemServer,None),Endpoint::new(34,ServiceManager,None))
}
fn main(){
""" + case + "\n}")


class BinderRelease(unittest.TestCase):
    def test_owner(self):
        exercise(r"""
let mut counts=vec![];
for path in ["","trace"] {
    let (owner,m)=peers();
    let b=output(path);
    assert!(b.send(&owner,&m,local("audio",4),false).is_err());
    let closed=Endpoint::new(36,ServiceManager,None);
    close(&closed);
    assert!(b.send(&owner,&closed,local("camera",6),true).is_err());
    assert!(b.send(&owner,&m,local("power",7),true).is_ok());
    let node=m.object(1).unwrap();
    counts.push((Arc::strong_count(&node),node.node_counts().unwrap(),Arc::weak_count(&node)));
    drop(node);
    close(&m);
    close(&owner);
    if !path.is_empty(){
        let log=finish(b,path);
        assert_eq!(log.matches("binder-offer ").count(),1);
        assert_eq!(log.matches("binder-release ").count(),1);
        assert!(log.lines().last().unwrap().ends_with("pid=32 name=power offer=1 proof=unreferenced"));
        assert!(!log.contains("camera"));
    }
}
assert_eq!(counts[0].0,counts[1].0);
assert_eq!(counts[0].1,counts[1].1);
assert_eq!(counts[0].2+1,counts[1].2);
""")

    def test_forwarded(self):
        exercise(r"""
for alive in [true,false] {
    let b=output("trace");
    let owner=Endpoint::new(32,SurfaceFlinger,None);
    let proxy=Endpoint::new(32,HostedActivity(1),None);
    let m=Endpoint::new(34,ServiceManager,None);
    let mut child=local("child",5);
    child.transfer(&owner,7,&proxy,|_|Ok(true)).unwrap();
    let mut w=wire::Writer::default();
    w.interface("android.os.IServiceManager").string("window");
    let mut offsets=vec![];
    w.handle(&mut offsets,1);
    assert!(b.send(&proxy,&m,Parcel::new(w.bytes,offsets),true).is_ok());
    drop(child);
    close(&proxy);
    close(&m);
    if !alive {close(&owner);}
    let log=finish(b,"trace");
    assert_eq!(log.matches("binder-offer ").count(),1);
    assert_eq!(log.contains("binder-release "),!alive);
    assert_eq!(log.contains("binder-release-incomplete "),alive);
    if !alive {assert!(log.contains("pid=32 name=window offer=1 proof=unreferenced"));}
    close(&owner);
}
""")

    def test_reuse(self):
        exercise(r"""
let b=output("trace");
let (o,m)=peers();
for name in ["audio","alias"] {
    assert!(b.send(&o,&m,local(name,7),true).is_ok());
}
assert!(!o.retire(7,false));
assert!(o.retire(7,true));
assert!(o.retire(7,true));
assert!(b.send(&o,&m,local("audio",7),true).is_ok());
let held=m.object(2).unwrap();
close(&m);
close(&o);
let log=finish(b,"trace");
assert_eq!(log.matches("binder-release ").count(),2);
assert!(log.contains("name=audio offer=1 proof=unreferenced"));
assert!(log.contains("name=alias offer=2 proof=unreferenced"));
assert!(!log.contains("offer=3"));
assert!(log.contains("binder-release-incomplete "));
assert_eq!(Arc::weak_count(&held),0);
""")

    def test_limit(self):
        exercise(r"""
let (o,m)=peers();
let b=output("trace");
for _ in 0..1025 {
    assert!(b.send(&o,&m,local("audio",5),true).is_ok());
    drop(m.drain(false));
}
close(&o);
close(&m);
let log=finish(b,"trace");
assert_eq!(log.matches("binder-offer ").count(),1025);
assert_eq!(log.matches("binder-release ").count(),1024);
assert_eq!(log.matches("binder-release-incomplete ").count(),1);
let mut failed=output("");
failed.first_use=Some(FirstUse::new(Some(File::open("trace").unwrap())));
let (o,m)=peers();
assert!(failed.send(&o,&m,local("audio",5),true).is_ok());
close(&o);
close(&m);
let mut sink=failed.first_use.unwrap();
assert!(sink.finish().is_err());
assert!(sink.finish().unwrap().is_none());
""")
