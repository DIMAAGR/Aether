"""Schedule a queued death across Health::release without a live transport."""
import unittest

from .health_cleanup import BASE, remote
from .constant_modules import pilot


def program():
    binder = BASE / "binder"
    parcel = binder / "parcel"
    definitions = (parcel / "mod.rs").read_text()
    lifetime = (parcel / "lifetime.rs").read_text()
    inbox = (parcel / "inbox.rs").read_text()
    base = remote()
    # Share HREL's real Peers adapter and watch/forget, replacing its failure
    # injector with the owner's actual endpoint. No transaction or FD traffic.
    pre = base[:base.index("#[derive(Default)]\nstruct HostService")]
    methods = base[base.index("    pub(crate) fn watch(&self, handle:"):]
    defs = definitions[definitions.index("pub(super) struct Object {"):
                       definitions.index("// Keep the test entry")]
    core = lifetime[lifetime.index("impl DeathSubscription {"):]
    constants = "\n".join(x for x in definitions.splitlines() if x.startswith(
        ("const MAX_OBJECTS:", "const OBJECT_SIZE:", "const TYPE_HANDLE:",
         "const MAX_ASYNC", "pub(crate) const ONE_WAY:")))
    return pre + r"""
use std::{sync::{Arc,Weak,Mutex,Condvar,atomic::{AtomicBool,Ordering}},
          os::fd::{AsFd, OwnedFd,BorrowedFd},collections::{BTreeMap,VecDeque},
          fs::File,time::Duration};
thread_local! { static ACKS:Cell<usize>=const {Cell::new(0)}; }
struct HostService(Arc<parcel::Endpoint>);
impl HostService {
    fn domain(&self)->&Self { self }
    fn notify(&self,_:u32,_:u32,_:Vec<u8>)->io::Result<()> { Ok(()) }
    fn change_reference(&self,h:u32,op:u8)->io::Result<()> {self.0.change_reference(h,op)}
    fn death_notification(&self,set:bool,h:Option<u32>,c:u64)->io::Result<()> {
        if !set && h.is_none() { ACKS.set(ACKS.get()+1); }
        if set { self.0.watch_death(h.unwrap(),c) } else { self.0.update_watch(h,c) }
    }
""" + methods + "\nmod node_refs {\n" + (binder / "node_refs.rs").read_text() + r"""
}
mod parcel {
    use super::*;
    use node_refs::{NodeRefs,NodeHold,STRONG,WEAK};
    type FixturePrincipal=();
    #[derive(Clone,Copy)]
    pub(super) struct ContextNode { binder:u64,cookie:u64 }
    pub(super) struct Parcel { bytes:Vec<u8>, offsets:Vec<u64>, file:Option<File> }
    const ASYNC_SPACE:usize=0; // no Message::Call in this schedule
    fn read_marker(_:BorrowedFd)->io::Result<()> { unreachable!() }
    fn write_marker(_:BorrowedFd)->io::Result<()> { unreachable!() }
    fn pipe(_:bool)->io::Result<[OwnedFd;2]> { unreachable!() }
    use crate::core::constants::android::binder::{OBJECT_SIZE, TYPE_HANDLE};
""" + constants + defs + core.replace("pub(in super::super)", "pub(super)") + (
        inbox[inbox.index("impl Message {"):].replace("pub(in super::super)", "pub(super)")
        .replace("crate::platforms::fd_events::pipe(false)", "pipe(false)")) + SCHEDULE


SCHEDULE = r"""
    impl Endpoint {
        fn take_control(&self)->Option<Message> {
            self.receive(false,None,|_|true).unwrap()
        }
        fn count(&self)->(usize,usize) {
            let o=self.objects.lock().unwrap();
            (o.imported.len(),o.subscriptions.len())
        }
        fn pin(self:&Arc<Self>,owner:&Arc<Self>)->(u32,BufferReference) {
            let obj=owner.export(ContextNode{binder:7,cookie:7}).unwrap();
            let handle=self.import(obj,Some(1)).unwrap();
            if let Some(Message::NodeWork(node,_))=owner.take_control() {
                let (acquire,_)=node.take_transitions();
                for kind in [WEAK,STRONG] {
                    if acquire & kind != 0 {node.acknowledge(kind).unwrap();}
                }
            }
            (handle,BufferReference::Imported(Arc::downgrade(self),handle))
        }
        fn death(&self,h:u32,s:&mut impl Service) {
            let Some(Message::Death(c))=self.take_control() else {panic!("missing death")};
            assert_eq!(c,u64::from(h));
            s.died(c);
        }
        fn cleared(&self,h:u32) {
            let Some(Message::DeathCleared(c))=self.take_control() else {
                panic!("missing DeathCleared; imported and subscriptions {:?}",self.count())
            };
            assert_eq!(c,u64::from(h));
            self.forget_watch(c); // successful delivery of opcode 12
        }
    }

    pub(super) fn run() {
        let endpoint=||Endpoint::new(1,(),None);
        let owner=endpoint();
        let e=endpoint();
        let peer=HostService(e.clone());
        let mut s=Observed::new(Health::new(&peer),|_|{});
        let (h,pin)=e.pin(&owner);
        assert_eq!(call(&mut s,1,Some(h)),0);
        drop(pin);
        assert_eq!(e.count(),(1,1));
"""


class HealthLateDeath(unittest.TestCase):
    def test_control(self):
        pilot(program()+r"""
        // The parcel for a second pending registration keeps the handle alive.
        let (_,remove)=e.pin(&owner);
        let (same,offer)=e.pin(&owner);
        assert_eq!(same,h);
        assert_eq!(call(&mut s,2,Some(h)),0);
        drop(remove);
        assert_eq!(call(&mut s,1,Some(same)),EX_SERVICE_SPECIFIC);
        idle(&s.health);
        {
            let table=e.objects.lock().unwrap();
            let r=&table.imported[&same];
            assert_eq!((r.strong,r.parcels),(0,1));
        }
        e.cleared(h);
        assert_eq!(e.count(),(1,0));
        assert_eq!(call(&mut s,1,Some(same)),0);
        drop(offer);
        owner.revoke_exports();
        e.death(h,&mut s);
        idle(&s.health);
        assert_eq!(ACKS.get(),1);
        assert_eq!(e.count(),(0,1));
        e.cleared(h);
        assert_eq!(e.count(),(0,0));
        assert!(e.take_control().is_none());
    }
}
fn main(){parcel::run()}
""")

    def test_late_death(self):
        pilot(program()+r"""
        s.died(0);
        s.died(u64::from(u32::MAX)+1);
        assert_eq!(ACKS.get(),0);
        let (_,remove)=e.pin(&owner);
        owner.revoke_exports();
        assert_eq!(call(&mut s,2,Some(h)),0);
        drop(remove);
        idle(&s.health);
        assert_eq!(e.count(),(0,1));
        let second=endpoint();
        let (new,offer)=e.pin(&second);
        assert_ne!(h,new);
        assert_eq!(call(&mut s,1,Some(new)),0);
        drop(offer);
        e.death(h,&mut s);
        assert_eq!(s.health.callbacks,[new]);
        assert_eq!(s.snapshot().generation,2);
        assert_eq!(s.snapshot().resources,1);
        assert_eq!(e.objects.lock().unwrap().imported[&new].strong,1);
        assert_eq!(WORK.with_borrow(|w|(w.reads,w.acquired,w.dropped)),(2,2,1));
        e.cleared(h);
        assert_eq!(ACKS.get(),1);
        assert_eq!(e.count(),(1,1));
        second.revoke_exports();
        e.death(new,&mut s);
        e.cleared(new);
        assert_eq!(ACKS.get(),2);
        idle(&s.health);
        assert_eq!(e.count(),(0,0));
        assert!(e.take_control().is_none());
    }
}
fn main(){parcel::run()}
""")
