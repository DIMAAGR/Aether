"""AET-249. Count eligible visits and detect a recursive post without blocking."""
import unittest

from .selecao import ROOT, pilot


def check(body):
    binder = ROOT / "src/subsystems/android/binder"
    owner = (binder / "parcel/mod.rs").read_text()
    source = (binder / "parcel/inbox.rs").read_text().replace("pub(in super::super)", "pub(super)")
    refs = (binder / "node_refs.rs").read_text()
    queue = (source[source.index("impl Message {"):source.index("impl Inbox {")]
             + owner[owner.index("struct Inbox {"):owner.index("pub(super) struct Endpoint")])
    methods = source[source.index("    pub(super) fn cancel_thread"):]
    post = "pub fn post(&self, message: Message) -> io::Result<()> {"
    assert methods.count(post) == 1
    # An actual recursive lock could hang the process. Only intercept attempts
    # on the single-threaded fault path, before post acquires its normal lock.
    methods = methods.replace(post, post + r"""
        if FAIL.load(Relaxed) && self.inbox.try_lock().is_err() {
            BLOCKED.fetch_add(1,Relaxed);
            return Err(io::ErrorKind::WouldBlock.into());
        }
    """)
    pilot(r"""
use std::{collections::VecDeque, fs::File, io::{self, Read}, os::fd::{AsFd,BorrowedFd,OwnedFd},
          sync::{Arc, Weak, Mutex, Condvar, atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed}},
          time::Duration, cell::Cell};
static BLOCKED:AtomicUsize=AtomicUsize::new(0);
static FAIL:AtomicBool=AtomicBool::new(false);
static READS:AtomicUsize=AtomicUsize::new(0);
static WRITES:AtomicUsize=AtomicUsize::new(0);
static PAIRS:AtomicUsize=AtomicUsize::new(0);
fn read_marker(_:BorrowedFd)->io::Result<()> {
    READS.fetch_add(1,Relaxed);
    if FAIL.load(Relaxed) {return Err(io::ErrorKind::Interrupted.into())}
    Ok(())
}
fn write_marker(_:BorrowedFd)->io::Result<()> {WRITES.fetch_add(1,Relaxed);Ok(())}
mod platforms {pub mod fd_events {
    use super::super::*;
    pub fn pipe(_:bool)->io::Result<[OwnedFd;2]> {
        PAIRS.fetch_add(1,Relaxed);
        let (a,b)=std::os::unix::net::UnixStream::pair()?;
        a.set_nonblocking(true)?;
        Ok([a.into(),b.into()])
    }
}}
mod node_refs {
""" + refs + r"""
}
mod parcel {
    use super::*;
    use node_refs::{NodeRefs,NodeHold,STRONG,WEAK};
    pub(super) struct Object { pub(super) owner:Weak<Endpoint>, pub(super) refs:Mutex<NodeRefs> }
    pub(super) struct Call {return_to:Option<Weak<()>>}
    pub(super) enum Message {
        NodeWork(Arc<Object>,Option<i64>), Death(u64), DeathCleared(u64), Call(Call),
        Reply{destination:Weak<()>, pin:NodeHold}, Dead((), Weak<()>),
    }
""" + queue + r"""
    impl Inbox {fn admits(&self,_:&Message)->bool {true}}
    pub(super) struct Endpoint {inbox:Mutex<Inbox>,changed:Condvar,notification:Option<[OwnedFd;2]>}
    impl Endpoint {
        fn new()->Arc<Self>{
            let fd=||OwnedFd::from(File::open("/dev/null").unwrap());
            Arc::new(Self{inbox:Mutex::new(Inbox{alive:true,wake:None,messages:VecDeque::new()}),
                       changed:Condvar::new(),notification:Some([fd(),fd()])})
        }
""" + methods + r"""
    pub(super) fn run(){
""" + body + r"""
    }
}
fn main(){parcel::run()}
""")


RELEASE = r"""
    let e=Endpoint::new();
    let obj=Arc::new(Object{owner:Arc::downgrade(&e), refs:Mutex::new(NodeRefs::default())});
    let pin=obj.hold(STRONG,Some(17)).unwrap();
    assert!(e.cancel_thread(17).is_err_and(|x|x.kind()==io::ErrorKind::InvalidData));
    assert!(matches!(e.receive(false,None,|_|true).unwrap(),Some(Message::NodeWork(_,Some(17)))));
    assert_eq!(obj.take_transitions(),(STRONG|WEAK,0));
    obj.acknowledge(WEAK).unwrap();
    obj.acknowledge(STRONG).unwrap();
    let ticket=Arc::new(());
    e.post(Message::Reply{destination:Arc::downgrade(&ticket),pin}).unwrap();
    FAIL.store(true,Relaxed);
    let error=if cancel {
        drop(ticket);
        e.cancel_thread(17).err()
    } else {
        e.receive(true,Some(&mut None),|_|true).err()
    };
    assert_eq!(error.unwrap().kind(),io::ErrorKind::Interrupted);
    assert_eq!(READS.load(Relaxed),2);
    assert_eq!(obj.node_counts().unwrap(),(0,0));
    eprintln!("blocked posts {}",BLOCKED.load(Relaxed));
    assert_eq!(BLOCKED.load(Relaxed),0);
    FAIL.store(false,Relaxed);
    assert!(matches!(e.receive(false,None,|_|true).unwrap(),
        Some(Message::NodeWork(node,None)) if Arc::ptr_eq(&node,&obj)));
    assert_eq!(obj.take_transitions(),(0,STRONG|WEAK));
    assert!(e.receive(false,None,|_|true).unwrap().is_none());
"""


class ParcelQueue(unittest.TestCase):
    def test_external_selection(self):
        check(r"""
    let mut visits=vec![];
    for (n,k) in [(1,1),(3,2),(256,256)] {
        let e=Endpoint::new();
        for i in 1..=n {e.post(Message::Death(i)).unwrap()}
        let calls=Cell::new(0);
        let mut reader=None;
        let before=READS.load(Relaxed);
        let picked=e.receive(true,Some(&mut reader),|m|{
            calls.set(calls.get()+1);
            matches!(m,Message::Death(i) if *i>=k)
        }).unwrap();
        assert!(matches!(picked,Some(Message::Death(i)) if i==k));
        assert!(reader.is_none());
        assert_eq!(READS.load(Relaxed)-before,usize::from(n==1));
        let left=e.drain(true).into_iter().map(|m|match m {
            Message::Death(i)=>i,_=>panic!()
        }).collect::<Vec<_>>();
        assert_eq!(left,(1..=n).filter(|i|*i!=k).collect::<Vec<_>>());
        assert_eq!(READS.load(Relaxed)-before,1);
        visits.push(calls.get());
    }
    assert_eq!(PAIRS.load(Relaxed),0);
    assert_eq!(WRITES.load(Relaxed),3);
    eprintln!("visits {visits:?}");
    assert_eq!(visits,[1,2,256]);
""")

    def test_receive_release(self):
        check("let cancel=false;" + RELEASE)

    def test_cancel_release(self):
        check("let cancel=true;" + RELEASE)

    def test_wait_modes(self):
        check(r"""
    let e=Endpoint::new();
    let mut a=None;
    let mut b=None;
    assert!(e.receive(true,Some(&mut a),|_|panic!()).unwrap().is_none());
    e.post(Message::Death(1)).unwrap();
    assert_eq!(a.take().unwrap().as_ref().read(&mut [0]).unwrap(),0);
    let visits=Cell::new(0);
    for out in [&mut a,&mut b] {
        assert!(e.receive(true,Some(out),|_|{visits.set(visits.get()+1);false}).unwrap().is_none());
    }
    assert_eq!(visits.get(),2);
    assert_eq!(PAIRS.load(Relaxed),2);
    assert!(Arc::ptr_eq(a.as_ref().unwrap(),b.as_ref().unwrap()));
    e.wake_readers();
    for fd in [a.take(),b.take()] {assert_eq!(fd.unwrap().as_ref().read(&mut [0]).unwrap(),0)}
    assert!(matches!(e.receive(false,Some(&mut a),|_|true).unwrap(),Some(Message::Death(1))));
    assert!(a.is_none());
    assert!(e.receive(false,None,|_|true).unwrap().is_none());
    e.post(Message::Death(2)).unwrap();
    let (tx,rx)=std::sync::mpsc::channel();
    let worker=e.clone();
    let sender=std::thread::spawn(move||{
        rx.recv_timeout(Duration::from_secs(2)).unwrap();
        worker.post(Message::Death(3)).unwrap()
    });
    let deadline=std::time::Instant::now()+Duration::from_secs(3);
    let sent=Cell::new(false);
    loop {
        assert!(std::time::Instant::now()<deadline);
        if let Some(m)=e.receive(true,None,|m|{
            if !sent.replace(true) {tx.send(()).unwrap()}
            matches!(m,Message::Death(3))
        }).unwrap(){assert!(matches!(m,Message::Death(3)));break}
    }
    sender.join().unwrap();
    assert!(e.receive(true,Some(&mut a),|_|false).unwrap().is_none());
    assert!(matches!(e.drain(true).pop_front(),Some(Message::Death(2))));
    assert_eq!(a.take().unwrap().as_ref().read(&mut [0]).unwrap(),0);
    assert!(e.receive(true,Some(&mut a),|_|panic!()).is_err_and(|x|x.kind()==io::ErrorKind::NotConnected));
    assert!(a.is_none());
""")
