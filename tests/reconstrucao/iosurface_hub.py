"""AET-241. Count hub work per registration probe and relay receive, without a UI."""
import unittest

from .selecao import ROOT, function, pilot


SOURCE = ROOT / "src/platforms/macos/iosurface_hub"


class IosurfaceHub(unittest.TestCase):
    def test_registration_probe(self):
        code = (SOURCE / "relay.rs").read_text()
        start = code.index("fn registered(")
        registered = code[start:code.index("\n}", start)]
        pilot(r"""
use std::{time::Duration,sync::{Arc,Mutex,MutexGuard},collections::HashMap,
          sync::atomic::{AtomicUsize,Ordering::Relaxed}};
type Key=(u64,u32,u32);
const TARGET:Key=(11,1,2);
const OTHER:Key=(11,1,3);
const WAIT:Duration=Duration::from_millis(500);
struct Meta { width:u32, height:u32 }
struct Slot { meta:Meta }
static PROBES:AtomicUsize=AtomicUsize::new(0);
static WAITS:AtomicUsize=AtomicUsize::new(0);
#[derive(Default)]
struct Slots(HashMap<Key,Arc<Slot>>);
impl Slots {
    fn get(&self,key:&Key)->Option<&Arc<Slot>> {
        PROBES.fetch_add(1,Relaxed);
        self.0.get(key)
    }
    fn contains_key(&self,key:&Key)->bool {
        PROBES.fetch_add(1,Relaxed);
        self.0.contains_key(key)
    }
}
#[derive(Default)]
struct State { slots:Slots }
struct Wake { arrival:Option<Arc<Slot>> }
impl Wake {
    fn wait_timeout_while<'a>(&self, mut state:MutexGuard<'a,State>, wait:Duration,
        mut missing:impl FnMut(&mut State)->bool)->Result<(MutexGuard<'a,State>,bool),()> {
        assert_eq!(wait,WAIT);
        assert_eq!(WAITS.fetch_add(1,Relaxed),0);
        if !missing(&mut state) { return Ok((state,false)) }
        assert!(missing(&mut state),"spurious wake");
        state.slots.0.insert(OTHER,picture());
        assert!(missing(&mut state),"different generation");
        if let Some(slot)=&self.arrival {
            state.slots.0.insert(TARGET,Arc::clone(slot));
            assert!(!missing(&mut state),"present even if size is wrong");
            Ok((state,false))
        } else {
            assert!(missing(&mut state),"deadline");
            Ok((state,true))
        }
    }
}
struct Shared { state:Mutex<State>, registered:Wake }
struct Hub { shared:Shared }
impl Hub {
""" + registered + r"""
}
fn picture()->Arc<Slot> { Arc::new(Slot{meta:Meta{width:16,height:4}}) }
fn main() {
    let mut work=vec![];
    for (early,late,correct) in [
        (true,false,true),(true,false,false),(false,true,true),
        (false,true,false),(false,false,true)
    ] {
        let slot=picture();
        let mut state=State::default();
        if early { state.slots.0.insert(TARGET,Arc::clone(&slot)); }
        let hub=Hub{shared:Shared{state:Mutex::new(state),
            registered:Wake{arrival:late.then(||Arc::clone(&slot))}}};
        WAITS.store(0,Relaxed);
        PROBES.store(0,Relaxed);
        let result=hub.registered(TARGET,[16,if correct {4}else{5}],WAIT);
        assert_eq!(result.is_some(),(early||late)&&correct);
        assert_eq!(WAITS.load(Relaxed),1);
        work.push(PROBES.load(Relaxed));
        drop(hub);
        if let Some(found)=result { assert!(Arc::ptr_eq(&found,&slot)); }
        assert_eq!(Arc::strong_count(&slot),1);
    }
    assert_eq!(work,[1,1,4,4,4],"one map probe per predicate");
}
""")

    def test_retirement_work(self):
        code = (SOURCE / "mod.rs").read_text() + (SOURCE / "publication.rs").read_text()
        protocol = code[code.index("pub(crate) const IOSURFACE_MAGIC"):code.index('unsafe extern "C"')]
        state = code[code.index("type Key ="):code.index("impl Drop for HubState")]
        relay = function((SOURCE / "relay.rs").read_text(), "relay_loop")
        self.assertIn("Instant::now()", relay)
        pilot(r"""
use std::{time::{Instant,Duration},collections::{HashMap,VecDeque},
    sync::{Arc,Weak,Mutex,MutexGuard,OnceLock,atomic::{AtomicUsize,Ordering::Relaxed}}};
""" + protocol + state + function(code, "valid_meta") + r"""
static LOCKS:AtomicUsize=AtomicUsize::new(0);
static TIMES:AtomicUsize=AtomicUsize::new(0);
static INDEX:AtomicUsize=AtomicUsize::new(0);
static RELEASES:AtomicUsize=AtomicUsize::new(0);
static RIGHTS:AtomicUsize=AtomicUsize::new(0);
static WELCOMES:AtomicUsize=AtomicUsize::new(0);
static BASE:OnceLock<Instant>=OnceLock::new();
static SCRIPT:Mutex<Vec<(i32,u32,bool,usize)>>=Mutex::new(Vec::new());
fn tick()->Instant {
    TIMES.fetch_add(1,Relaxed);
    let sec=SCRIPT.lock().unwrap()[INDEX.load(Relaxed)-1].3;
    *BASE.get_or_init(Instant::now)+Duration::from_secs(sec as u64)
}
#[derive(Default)]
struct Counted(Arc<Mutex<HubState>>);
impl Counted {
    fn lock(&self)->std::sync::LockResult<MutexGuard<'_,HubState>> {
        LOCKS.fetch_add(1,Relaxed);
        self.0.lock()
    }
}
#[derive(Default)]
struct Shared { state:Counted }
struct Slot(Weak<Mutex<HubState>>);
impl Drop for Slot {
    fn drop(&mut self) {
        if let Some(table)=self.0.upgrade() {
            assert!(table.try_lock().is_ok(),"release outside state lock");
            RELEASES.fetch_add(1,Relaxed);
        }
    }
}
fn register(shared:&Shared,port:u32,meta:SlotMeta) {
    assert_eq!(port,71);
    let table=&shared.state.0;
    let mut state=table.try_lock().unwrap();
    assert!(!state.slots.contains_key(&key(&meta)),"expire before re-registration");
    state.slots.insert(key(&meta),Arc::new(Slot(Arc::downgrade(table))));
}
fn welcome(shared:&Shared,port:u32) {
    assert_eq!(port,71);
    assert!(shared.state.0.try_lock().is_ok());
    WELCOMES.fetch_add(1,Relaxed);
}
unsafe fn mach_task_self()->u32 {1}
unsafe fn mach_port_deallocate(task:u32,port:u32) {
    assert_eq!((task,port),(1,71));
    RIGHTS.fetch_add(1,Relaxed);
}
const DISCONNECT:i32=-1;
unsafe fn mach_msg(dst:*mut MachMsgHeader,opts:i32,send:u32,capacity:u32,
                   recv:u32,ms:u32,notify:u32)->i32 {
    let index=INDEX.fetch_add(1,Relaxed);
    let (kind,generation,timed,_)=SCRIPT.lock().unwrap()[index];
    assert_eq!((send,capacity,recv,ms,notify),(0,size_of::<SlotMsgRecv>() as u32,7,1000,0));
    assert_eq!(opts,MACH_RCV_MSG|if timed {MACH_RCV_TIMEOUT}else{0});
    if matches!(kind,DISCONNECT|MACH_RCV_TIMED_OUT) { return kind }
    let meta=SlotMeta{token:11,slot:1,generation,width:16,height:4,bytes_per_row:64,opaque:1};
    let mut hdr=MachMsgHeader{msgh_id:kind,..Default::default()};
    // SAFETY: relay supplies an aligned SlotMsgRecv, whose prefix fits NoteMsg.
    unsafe {
        if kind==MSG_RETIRE {
            hdr.msgh_size=size_of::<NoteMsg>() as u32;
            dst.cast::<NoteMsg>().write(NoteMsg{hdr,meta});
        } else if kind==MSG_STOP {
            hdr.msgh_size=size_of::<StopMsg>() as u32;
            dst.write(hdr);
        } else {
            hdr.msgh_bits=MACH_MSGH_BITS_COMPLEX;
            hdr.msgh_size=size_of::<SlotMsgSend>() as u32;
            dst.cast::<SlotMsgRecv>().write(SlotMsgRecv{hdr,meta,
                body:MachMsgBody{msgh_descriptor_count:1},
                desc:MachMsgPortDescriptor{name:71,kind:MACH_MSG_PORT_DESCRIPTOR,..Default::default()},
                ..Default::default()});
        }
    }
    KERN_SUCCESS
}
""" + relay.replace("Instant::now()", "tick()") + r"""
fn run(events:Vec<(i32,u32,bool,usize)>)->(Shared,usize,usize,usize) {
    let count=events.len();
    *SCRIPT.lock().unwrap()=events;
    for counter in [&LOCKS,&TIMES,&INDEX,&RELEASES,&RIGHTS,&WELCOMES] { counter.store(0,Relaxed); }
    let shared=Shared::default();
    relay_loop(7,&shared);
    assert_eq!(INDEX.load(Relaxed),count);
    (shared,LOCKS.load(Relaxed),TIMES.load(Relaxed),RELEASES.load(Relaxed))
}
fn main() {
    let (idle,locks,times,releases)=run(vec![
        (MSG_PRESENTER_PORT,0,false,0),(MSG_IOSURFACE_SLOT,0,false,0),
        (MSG_IOSURFACE_SLOT,1,false,0),(MSG_STOP,0,false,0)]);
    assert_eq!(WELCOMES.load(Relaxed),1);
    assert_eq!(RIGHTS.load(Relaxed),1);
    assert_eq!(idle.state.0.lock().unwrap().slots.len(),1);
    assert_eq!(releases,0);
    let (busy,b_locks,b_times,b_releases)=run(vec![
        (MSG_RETIRE,99,false,0),(MSG_IOSURFACE_SLOT,1,false,0),
        (MSG_RETIRE,1,false,0),(MSG_RETIRE,1,true,1),
        (MACH_RCV_TIMED_OUT,0,true,4),(MSG_IOSURFACE_SLOT,1,true,5),
        (MSG_RETIRE,1,false,5),(DISCONNECT,0,true,10)]);
    assert_eq!(b_releases,2);
    assert!(busy.state.0.lock().unwrap().slots.is_empty());
    let mut events=vec![];
    for generation in 1..=17 {
        events.push((MSG_IOSURFACE_SLOT,generation,generation>1,0));
        events.push((MSG_RETIRE,generation,generation>1,0));
    }
    events.push((MSG_STOP,0,true,0));
    let (full,_,_,removed)=run(events);
    let state=full.state.0.lock().unwrap();
    assert_eq!(removed,1);
    assert_eq!((state.slots.len(),state.retired.len()),(16,16));
    assert!(!state.slots.contains_key(&(11,1,1)));
    assert_eq!((locks,times),(0,0),"no retirement work without retired slots");
    assert!(b_locks<=8 && b_times<=6,"busy locks={b_locks}, times={b_times}");
}
""")
