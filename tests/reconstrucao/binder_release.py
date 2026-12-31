"""AET-165. Translated objects, posts and final ownership in an isolated broker."""
import unittest

from .studio_sources import collector_source
from .selecao import ROOT, function, pilot


def exercise(case):
    directory = ROOT / "src/subsystems/android/binder"

    def source(name):
        return (directory / (name + ".rs")).read_text().split("#[cfg(test)]\nmod tests")[0]

    domain = source("domain/request")
    begin = domain.index("        let packages =", domain.index(" fn send_call("))
    body = domain[begin:domain.index("    pub(in super::super) fn send_reply(", begin)]
    body = body[:body.index("        // Never materialize a private payload")] + body[body.index("        let sender ="):]
    context = source("domain/context")
    begin = context.index("    pub(in super::super) fn finish_observation(")
    finish = context[begin:context.index("\n    }", begin) + 6].replace("pub(in super::super) ", "pub(super) ")
    once = function(domain, "once")
    parts = {name: source("parcel/" + name) for name in ("codec", "inbox", "lifetime", "rights")}
    parcel = source("parcel/mod")
    for name, text in parts.items():
        parcel = parcel.replace(f"\nmod {name};\n", "\n", 1) + f"\nmod {name} {{\n{text}\n}}\n"
    constants = ROOT / "src/core/constants"
    pilot(f"""
mod core {{pub mod constants {{
    #[path="{constants}/environment/mod.rs"] pub mod environment;
    #[path="{constants}/units/bytes.rs"] pub mod units;
    pub mod android {{
        #[path="{constants}/android/binder.rs"] pub mod binder;
        #[path="{constants}/android/interfaces.rs"] pub mod interfaces;
        #[path="{constants}/android/memory.rs"] pub mod memory;
    }}
}}}}
mod shared {{pub mod codecs {{pub mod binary {{
    #[path="{ROOT}/src/shared/codecs/binary/little_endian.rs"] pub mod little_endian;
}}}}}}
""" + r"""
use std::{io,fs::{self,File},sync::{Arc,Weak,Mutex}};
mod platforms {
    pub mod unix_rights {
        use std::{fs::File,io,os::fd::BorrowedFd};
        pub fn receive_marked_descriptor(_:BorrowedFd)->io::Result<File>{unreachable!()}
        pub fn receive_marked_file(_:BorrowedFd)->io::Result<File>{unreachable!()}
    }
    pub mod fd_events {
        use std::{io,os::fd::{BorrowedFd,OwnedFd}};
        pub fn read_marker(_:BorrowedFd)->io::Result<()>{unreachable!()}
        pub fn write_marker(_:BorrowedFd)->io::Result<()>{unreachable!()}
        pub fn pipe(_:bool)->io::Result<[OwnedFd;2]>{unreachable!()}
    }
    pub mod memory {pub mod file {
        pub fn readonly_shm(_:&std::fs::File,_:u64)->std::io::Result<bool>{unreachable!()}
        pub fn writable_shm(_:&std::fs::File,_:u64)->std::io::Result<bool>{unreachable!()}
    }}
}
mod android {pub mod graphics_allocator {pub fn valid_buffer_size(_:u64)->bool{unreachable!()}}}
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
use io::{ErrorKind,Write};
""" + once + r"""
impl Broker{
""" + finish + r"""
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
        let mut end=log.lines().rev();
        assert_eq!(end.next(),Some("binder-release-end offers=1 confirmed=1"));
        assert!(end.next().unwrap().ends_with("pid=32 name=power offer=1 proof=unreferenced"));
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

    def test_terminal(self):
        exercise(r"""
output("").finish_observation().unwrap();
for (n,held,count) in [(0,false,false),(1,false,true),(1,true,false),(1025,false,false)] {
    let mut b=output("trace");
    if count {b.transactions=Some(Box::default());}
    let (o,m)=peers();
    for _ in 0..n {
        assert!(b.send(&o,&m,local("display",3),true).is_ok());
        drop(m.drain(false));
    }
    close(&m);
    if !held {close(&o);}
    b.finish_observation().unwrap();
    b.finish_observation().unwrap();
    close(&o);
    let log=fs::read_to_string("trace").unwrap();
    let confirmed=if held {0} else {n.min(1024)};
    let end=format!("binder-release-end offers={n} confirmed={confirmed}");
    assert_eq!(log.matches("binder-release-end ").count(),1);
    assert!(log.lines().any(|line|line==end));
    if count {
        assert!(log.contains(&(end+"\nbinder-count ")));
        assert!(log.ends_with("binder-count-end keys=1 absent=0\n"));
    } else {assert_eq!(log.lines().last(),Some(end.as_str()));}
}
let mut broken=output("");
broken.first_use=Some(FirstUse::new(Some(File::open("trace").unwrap())));
assert!(broken.finish_observation().is_err());
broken.finish_observation().unwrap();
""")

    def test_reader(self):
        """Feed the exact broker bytes into the Admin reader used by Studio."""
        import json
        import tempfile
        from pathlib import Path
        from .offer_report import CASES, BrokerReader

        with tempfile.TemporaryDirectory() as tmp:
            directory = json.dumps(tmp, ensure_ascii=False)
            exercise("let dir=std::path::Path::new(" + directory + ");" + r"""
for held in [false,true] {
    let mut b=output("trace");
    b.transactions=Some(Box::default());
    let (o,m)=peers();
    for name in ["power","alias","power"] {
        b.send(&o,&m,local(name,7),true).unwrap();
        drop(m.drain(false));
    }
    close(&m);
    if !held {close(&o);}
    b.finish_observation().unwrap();
    close(&o);
    fs::copy("trace",dir.join(if held {"held"} else {"free"})).unwrap();
}
""")
            collector = collector_source().split("#[cfg(test)]\nmod tests {", 1)[0]
            probe = r"""
#[test]
fn producer() {
    let s=fixture();
    for (held,text) in [(false,FREE_TRACE),(true,HELD_TRACE)] {
        let r=put(&s,text);
        assert!(r.verified(),"{text}");
        assert_eq!(r.partial(),held);
        assert_eq!(r.offers(0).map(|o|o.ordinal).collect::<Vec<_>>(),[1,3]);
        assert_eq!(r.offers(1).map(|o|o.ordinal).collect::<Vec<_>>(),[2]);
        assert!(r.offers(0).chain(r.offers(1)).all(|o|
            o.pid==32 && if held {o.confirmed_us.is_none()}
            else {o.confirmed_us.is_some_and(|us|us>=o.offered_us)}));
        let cut=text.split_once("binder-release-end ").unwrap().0;
        let incomplete=put(&s,cut);
        assert!(!incomplete.verified() && incomplete.offers(0).next().is_none());
    }
}
"""
            for name in ("free", "held"):
                path = json.dumps(str(Path(tmp) / name), ensure_ascii=False)
                probe = probe.replace(name.upper()+"_TRACE", f"include_str!({path})")
            BrokerReader.run_case(self, "producer", "#![allow(dead_code)]\n"+collector+CASES+probe)
