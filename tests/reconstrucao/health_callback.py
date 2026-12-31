"""AET-165. Synthetic Binder admission and cost per Health request."""
import unittest

from . import health_cost
from .constant_modules import pilot
from .linux_words import WORDS
from .selecao import ROOT


def transfer():
    base = ROOT / "src/subsystems/android/binder/parcel"
    rights = (base / "rights.rs").read_text()
    # Use real offset validation, transfer and translation. The synthetic
    # endpoint table has a local export and a reference returning to its owner.
    methods = rights[rights.index("    pub(crate) fn file_offset("):]
    return ("use crate::core::constants::android::binder::{OBJECT_SIZE,TYPE_HANDLE,TYPE_BINDER,TYPE_FD};\n"
            + r"""
use std::sync::{Arc,Weak};
const STRONG:u8=1;
struct ContextNode { flags:u32,binder:u64,cookie:u64 }
struct Object { owner:Weak<Endpoint>, node:ContextNode }
impl Object {
    fn hold(&self,_:u8,_:Option<i64>)->io::Result<()> { Ok(()) }
}
enum BufferReference { Local{_hold:()}, Imported(Weak<Endpoint>,u32) }
#[derive(Default)]
struct Endpoint { back: Weak<Endpoint> }
impl Endpoint {
    fn export(self:&Arc<Self>,node:ContextNode)->io::Result<Arc<Object>> {
        Ok(Arc::new(Object{owner:Arc::downgrade(self),node}))
    }
    fn object(&self,h:u32)->io::Result<Arc<Object>> {
        assert_eq!(h,9);
        self.back.upgrade().unwrap().export(ContextNode{flags:0,binder:17,cookie:9})
    }
    fn import(&self,o:Arc<Object>,_:Option<i64>)->io::Result<u32> {
        Ok(o.node.binder as u32 + 10)
    }
}
#[derive(Default)]
struct Payload { bytes:Vec<u8>,offsets:Vec<u64>,references:Vec<BufferReference>,
                 tube:Option<()>,file:Option<()> }
impl Payload {
    fn check_tube(&self)->io::Result<()> { panic!("no tubes") }
""" + methods.replace("pub(in super::super)", "pub(crate)"))


def program(body):
    pilot(WORDS + health_cost.instrument(False) + health_cost.HARNESS.split("fn exercise(")[0] + body)


class HealthCallback(unittest.TestCase):
    def test_boundary(self):
        program(transfer() + r"""
fn payload(token:&str)->Payload {
    let mut w=Writer::default();
    w.interface(token);
    let at=w.bytes.len() as u64;
    w.i32(TYPE_BINDER as i32).i32(0).i64(3).i64(1).i32(12);
    Payload{bytes:w.bytes,offsets:vec![at],..Default::default()}
}
fn main() {
    let recipient=Arc::new(Endpoint::default());
    let sender=Arc::new(Endpoint{back:Arc::downgrade(&recipient)});
    let mut reports=Vec::new();
    let mut health=Observed::new(Health::new(&Clients),|r|reports.push(r));
    let dispatched=Cell::new(0);
    let mut route=|mut p:Payload,code:u32,permit:bool|->io::Result<i32>{
        p.transfer(&sender,1,&recipient,|file| {assert!(!file); Ok(permit)})?;
        dispatched.set(dispatched.get()+1);
        let answer=health.answer(&Call{node:1,pid:1,security_context:&[],code,uid:1000,
            parcel:&p.bytes,objects:&p.offsets});
        Ok(i32::from_le_bytes(answer.bytes[..4].try_into().unwrap()))
    };
    assert_eq!(route(payload(DESCRIPTOR),1,false).unwrap_err().kind(),
               io::ErrorKind::PermissionDenied);
    let mut p=payload(DESCRIPTOR);
    p.offsets.push(p.offsets[0]);
    assert_eq!(route(p,1,true).unwrap_err().kind(),io::ErrorKind::InvalidInput);
    assert_eq!(dispatched.get(),0);
    for code in [REGISTER_CALLBACK,UNREGISTER_CALLBACK] {
        assert_eq!(route(payload("another"),code,true).unwrap(),EX_SECURITY);
        let mut p=payload(DESCRIPTOR);
        p.offsets.clear();
        assert_eq!(route(p,code,true).unwrap(),EX_BAD_PARCELABLE);
        let mut p=payload(DESCRIPTOR);
        p.bytes.truncate(p.bytes.len()-4);
        assert_eq!(route(p,code,true).unwrap(),EX_BAD_PARCELABLE);
        let mut p=payload(DESCRIPTOR);
        let at=p.offsets[0] as usize;
        p.bytes[at..at+4].copy_from_slice(&TYPE_HANDLE.to_le_bytes());
        p.bytes[at+8..at+12].copy_from_slice(&9u32.to_le_bytes());
        assert_eq!(route(p,code,true).unwrap(),EX_BAD_PARCELABLE);
    }
    assert_eq!(route(payload(DESCRIPTOR),2,true).unwrap(),EX_ILLEGAL_ARGUMENT);
    assert_eq!(WORK.with(RefCell::take),Work::default());
    // The NDK server reads one argument. There is no Java-style EOF check.
    let mut p=payload(DESCRIPTOR);
    p.bytes.extend_from_slice(&37i32.to_le_bytes());
    assert_eq!(route(p,1,true).unwrap(),0);
    let mut p=payload(DESCRIPTOR);
    let at=p.offsets[0] as usize;
    let next=p.bytes.len();
    p.bytes.extend_from_within(at..);
    p.bytes[next+8..next+12].copy_from_slice(&4u32.to_le_bytes());
    p.offsets.push(next as u64);
    assert_eq!(route(p,2,true).unwrap(),0);
    let w=WORK.with(RefCell::take);
    assert_eq!((w.acquired,w.reads,w.dropped),(1,1,1));
    assert_eq!(w.watches,[13]);
    assert_eq!(w.released,[(13,false)]);
    assert_eq!(w.calls.len(),1);
    assert_eq!(w.calls[0].0,13);
    assert_eq!(reports.iter().map(|r|(r.generation,r.consumers)).collect::<Vec<_>>(),
               [(0,0),(1,1),(1,0)]);
    println!("dispatches={} acquired=1 dropped=1",dispatched.get());
}
""")

    def test_repeated(self):
        program(r"""
fn check(reads:usize, starts:usize, stops:usize, watches:&[u32],
         releases:&[(u32,bool)], notified:&[u32], external:bool) {
    let w=WORK.with(RefCell::take);
    assert_eq!((w.reads,w.acquired,w.dropped),(reads,starts,stops));
    assert_eq!(w.watches,watches);
    assert_eq!(w.released,releases);
    assert_eq!(w.calls.iter().map(|c|c.0).collect::<Vec<_>>(),notified);
    let expected=Health::<Clients>::notification(&PowerSource{external,..Default::default()});
    assert!(w.calls.iter().all(|(_,bytes)|bytes==&expected));
    println!("read={reads} start={starts} stop={stops} watch={watches:?} notify={notified:?}");
}
fn main() {
    let mut reports=Vec::new();
    let mut h=Observed::new(Health::new(&Clients),|r|reports.push(r));
    h.health.read=|| {PowerSource::read()?;Err(io::ErrorKind::Other.into())};
    assert_eq!(call(&mut h,1,Some(7)),EX_SERVICE_SPECIFIC);
    check(1,1,1,&[],&[],&[],false);
    h.health.read=PowerSource::read;
    assert_eq!(call(&mut h,1,Some(7)),0);
    check(1,1,0,&[7],&[],&[7],false);
    assert_eq!(call(&mut h,1,Some(7)),0);
    check(1,0,0,&[],&[],&[7],false);
    assert_eq!(call(&mut h,1,Some(8)),0);
    check(1,0,0,&[8],&[],&[8],false);
    h.health.read=|| Ok(PowerSource{external:true,..PowerSource::read()?});
    assert_eq!(call(&mut h,1,Some(8)),0);
    check(1,0,0,&[],&[],&[7,8],true);
    assert_eq!(call(&mut h,1,Some(8)),0);
    check(1,0,0,&[],&[],&[8],true);
    assert_eq!(call(&mut h,3,None),0);
    check(1,0,0,&[],&[],&[7,8],true);
    assert_eq!(call(&mut h,2,Some(7)),0);
    assert_eq!(call(&mut h,2,Some(7)),EX_ILLEGAL_ARGUMENT);
    check(0,0,0,&[],&[(7,false)],&[],true);
    h.died(8);
    h.died(8);
    check(0,0,1,&[],&[(8,true)],&[],true);
    assert_eq!(reports.iter().map(|r|(r.generation,r.consumers,r.resources)).collect::<Vec<_>>(),
        [(0,0,0),(1,1,1),(1,2,1),(1,1,1),(1,0,0)]);
}
""")
