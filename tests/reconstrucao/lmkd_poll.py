"""AET-249. Run the service loop against synthetic readiness and private FDs."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot


def check(body):
    owner = ROOT / "src/subsystems/android/lmkd"
    source = (owner / "supervision.rs").read_text()
    common = (owner / "mod.rs").read_text()
    loop = (source[source.index("fn gone("):source.index("    fn run(")]
            + common[common.index("    fn shared("):common.index("    fn property(")]
            + source[source.index("    fn run("):source.index("    fn forget_the_dead(")])
    hook = "fn pending(ready: &Ready) -> bool {"
    assert loop.count(hook) == 1
    loop = loop.replace(hook, hook + """
        if ready.death { VISITS.fetch_add(1,Relaxed); }
    """)
    pilot(FRESH_COUNTER + r"""
use std::{cell::RefCell,fs::File,io::{self,Read,Write},
    os::{fd::{AsFd,AsRawFd,BorrowedFd},unix::net::UnixStream},
    sync::{Arc,Weak,Mutex,MutexGuard},time::{Instant,Duration}};
static VISITS:AtomicUsize=AtomicUsize::new(0);
static DISPATCH:AtomicUsize=AtomicUsize::new(0);
static BUSY:AtomicUsize=AtomicUsize::new(0);
const MAX_CLIENTS:usize=3;
type Poll=Box<dyn FnMut(&[Interest])->io::Result<Vec<Ready>>>;
thread_local! {static POLL:RefCell<Option<Poll>>=RefCell::new(None);}
struct Interest<'a>{fd:BorrowedFd<'a>,read:bool,write:bool}
#[derive(Clone,Default)]
struct Ready{death:bool,read:bool,error:bool,hangup:bool,invalid:bool}
mod fd_events {
    use super::*;
    pub fn poll(items:&[Interest],_:Option<Duration>)->io::Result<Vec<Ready>>{
        assert!(items.iter().all(|i|i.read && !i.write));
        POLL.with(|p|p.borrow_mut().as_mut().unwrap()(items))
    }
}
struct Watchdog;
impl Watchdog{fn watch(&self){BUSY.fetch_add(1,Relaxed);}}
struct Monitor(File);
impl Monitor{fn drain(&mut self){panic!("unexpected pressure")}}
enum Source{Host(Monitor),Script(UnixStream)}
impl AsFd for Source{fn as_fd(&self)->BorrowedFd<'_>{
    match self {Self::Host(m)=>m.0.as_fd(),Self::Script(s)=>s.as_fd()}
}}
type PacketStream=File;
struct Client{pid:u32,stream:Arc<PacketStream>}
struct Process{ended:Arc<File>}
type Dying=Process;
struct Registry {entries:Vec<Process>, expired:Option<Weak<File>>}
impl Registry{
    fn processes(&self)->impl Iterator<Item=&Process>{
        if let Some(old)=&self.expired {assert_eq!(old.strong_count(),0,"stale snapshot")}
        self.entries.iter()
    }
}
struct Shared{registry:Registry}
struct Service {
    clients:Vec<Client>,dying:Option<Dying>,shared:Arc<Mutex<Shared>>,events:Vec<i32>
}
fn fd()->Arc<File>{Arc::new(File::open("/dev/null").unwrap())}
fn service()->Service{
    Service{clients:(1..=3).map(|pid|Client{pid,stream:fd()}).collect(),
        dying:Some(Process{ended:fd()}), shared:Arc::new(Mutex::new(Shared{
        registry:Registry{entries:(0..3).map(|_|Process{ended:fd()}).collect(),expired:None}})),
        events:Vec::with_capacity(32)}
}
fn exercise(s:&mut Service,poll:impl FnMut(&[Interest])->io::Result<Vec<Ready>>+'static)->io::Result<()>{
    POLL.with(|p|*p.borrow_mut()=Some(Box::new(poll)));
    let (listener,_peer)=UnixStream::pair()?;
    s.run(listener,Source::Host(Monitor(File::open("/dev/null")?)),&Watchdog)
}
""" + loop + r"""
    fn drop_client(&mut self,index:usize){self.events.push(-(self.clients.remove(index).pid as i32))}
    fn forget_the_dead(&mut self){self.events.push(10)}
    fn command(&mut self,index:usize){
        self.events.push(self.clients[index].pid as i32);
        self.clients.remove(index);
    }
    fn accept(&mut self,_:&mut UnixStream)->bool{
        DISPATCH.store(FRESH.load(Relaxed),Relaxed);
        self.events.push(20); false
    }
    fn follow(&mut self,_:u8)->io::Result<u8>{unreachable!()}
    fn next_look(&self,_:Option<Instant>)->Option<Instant>{None}
    fn relieve(&self){}
}
fn main(){
""" + body + "\n}")


class LmkdPoll(unittest.TestCase):
    def test_ready_cost(self):
        check(r"""
    let mut service=service();
    exercise(&mut service,|items|{
        assert_eq!(items.len(),9);
        let mut r=vec![Ready::default();9];
        r[0].hangup=true;
        r[2].error=true;
        r[3].read=true;
        r[4].hangup=true;
        r[4].read=true;
        for item in &mut r[5..]{item.death=true}
        r[7].invalid=true;
        r[8].read=true;
        FRESH.store(0,Relaxed);
        Ok(r)
    }).unwrap();
    assert_eq!(service.events,[-3,-1,10,2,20]);
    assert!(service.dying.is_none());
    let visits=VISITS.load(Relaxed);
    let fresh=DISPATCH.load(Relaxed);
    eprintln!("pending {visits}, dispatch allocations {fresh}");
    assert_eq!((visits,fresh),(4,0));
""")

    def test_poll_allocations(self):
        check(r"""
    let mut service=service();
    let counts=Arc::new(Mutex::new(Vec::with_capacity(4)));
    let recorded=counts.clone();
    let mut round=0;
    exercise(&mut service,move |items|{
        let cost=FRESH.load(Relaxed);
        if round>0 {recorded.lock().unwrap().push(cost)}
        assert_eq!(items.len(),9);
        round+=1;
        let mut r=vec![Ready::default();9];
        if round==5 {r[0].read=true}
        FRESH.store(0,Relaxed);
        Ok(r)
    }).unwrap();
    let observed=counts.lock().unwrap();
    eprintln!("fresh between polls {observed:?}");
    assert_eq!(observed.as_slice(),[1,1,1,1]);
""")

    def test_rotation(self):
        check(r"""
    let mut service=service();
    let shared=service.shared.clone();
    let streams:Vec<_>=service.clients.iter().map(|c|Arc::downgrade(&c.stream)).collect();
    let mut round=0;
    let err=exercise(&mut service,move |items|{
        round+=1;
        let mut shared=shared.try_lock().expect("registry locked across poll");
        let registry=&mut shared.registry;
        let mut r=vec![Ready::default();items.len()];
        match round {
            1=>{
                assert_eq!(items.len(),9);
                let old=registry.entries.remove(0);
                assert_eq!(items[5].fd.as_raw_fd(),old.ended.as_raw_fd());
                assert_eq!(Arc::strong_count(&old.ended),2);
                registry.expired=Some(Arc::downgrade(&old.ended));
                drop(old);
                assert_eq!(registry.expired.as_ref().unwrap().strong_count(),1);
                return Err(io::ErrorKind::Interrupted.into());
            }
            2=>{
                assert_eq!(items.len(),8);
                for (i,stream) in streams.iter().enumerate(){
                    assert_eq!(stream.strong_count(),2);
                    assert_eq!(stream.upgrade().unwrap().as_raw_fd(),items[i+2].fd.as_raw_fd());
                }
                r[2].read=true;
                r[3].invalid=true;
                r[4].read=true;
                r[7].hangup=true;
            }
            3=>{
                assert_eq!(items.len(),4);
                assert!(streams.iter().all(|s|s.strong_count()==0));
                r[2].error=true;
            }
            4=>return Err(io::ErrorKind::BrokenPipe.into()),
            _=>unreachable!()
        }
        Ok(r)
    }).unwrap_err();
    assert_eq!(err.kind(),io::ErrorKind::BrokenPipe);
    assert_eq!(service.events,[-2,1,3,10]);
    assert!(service.dying.is_none());
    assert_eq!(BUSY.load(Relaxed),2);
""")
