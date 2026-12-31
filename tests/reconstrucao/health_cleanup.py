"""Independent checks of native notification and Binder ownership in Health."""
import unittest

from . import health_cost
from .observation_controls import once
from .selecao import ROOT, function
from .constant_modules import pilot


BASE = ROOT / "src/subsystems/android"
IDLE = r"""
fn idle(p:&Health<'_,impl Peers>) {
    assert!(p.callbacks.is_empty());
    assert_eq!(p.callbacks.capacity(),0);
    assert!(p.changes.is_none() && p.known.is_none());
}
"""


def remote():
    service = (BASE / "health/mod.rs").read_text()
    binder = BASE / "binder/host_service"
    owner = (binder / "registration.rs").read_text()
    start = owner.index("    pub(crate) fn watch(")
    domain = (BASE / "binder/domain/connection.rs").read_text()
    pair = domain[domain.index("    pub(in super::super) fn retain_and_watch("):
                  domain.index("    pub(crate) fn transport_looper_entered(")]
    constants = "use crate::core::constants::android::binder::{RETAIN, RELEASE};"
    return (health_cost.instrument(False) + health_cost.HARNESS.split("struct Clients;")[0]
            + IDLE + service[service.index("impl Peers for HostService"):service.index("struct Health<")]
            + constants + r"""
#[derive(Default)]
struct HostService {
    fault:char, cookie:Option<u64>, retained:Cell<bool>, watched:Cell<bool>, order:RefCell<String>,
    duplicates:Cell<usize>
}
impl HostService {
    fn domain(&self)->&Self { self }
    fn record(&self, step:char)->io::Result<()> {
        self.order.borrow_mut().push(step);
        if self.fault == 'b' && step == 'w' { return Err(io::ErrorKind::InvalidData.into()); }
        if self.fault == 'b' && step == 'l' { return Err(io::ErrorKind::BrokenPipe.into()); }
        if step == self.fault { return Err(io::ErrorKind::NotConnected.into()); }
        Ok(())
    }
    fn change_reference(&self,h:u32,op:u8)->io::Result<()> {
        assert_eq!(h,7);
        assert!(op==RETAIN || op==RELEASE);
        self.record(if op==RETAIN {'r'} else {'l'})?;
        assert!(!self.watched.get());
        assert_ne!(self.retained.replace(op==RETAIN),op==RETAIN);
        Ok(())
    }
    fn death_notification(&self,set:bool,h:Option<u32>,cookie:u64)->io::Result<()> {
        assert_eq!(cookie,self.cookie.unwrap_or(7));
        // The repeated died() below injects a second notification without
        // another broker delivery. No second ACK can consume the same death.
        if !set && h.is_none() && self.order.borrow().contains('a') {
            self.duplicates.set(self.duplicates.get()+1);
            return Err(io::ErrorKind::InvalidInput.into());
        }
        assert!(self.retained.get());
        if h.is_none() {
            assert!(!set && self.watched.get());
            return self.record('a');
        }
        assert_eq!(h,Some(7));
        self.record(if set {'w'} else {'u'})?;
        assert_ne!(self.watched.replace(set),set);
        Ok(())
    }
    fn notify(&self,h:u32,code:u32,bytes:Vec<u8>)->io::Result<()> {
        assert_eq!((h,code),(7,HEALTH_INFO_CHANGED));
        assert!(self.watched.get() && !bytes.is_empty());
        self.record('n')
    }
""" + owner[start:owner.index("    /// Call a watched", start)]
            + pair.replace("pub(in super::super) ", "")
            + "}\n")


def native():
    mac = ROOT / "src/platforms/macos"
    events = (mac / "fd_events.rs").read_text()
    usage = (mac / "process/session_usage.rs").read_text()
    notification = events[events.index("pub(crate) struct Notification {"):]
    # Omit the unrelated wall clock queue entry point.
    notification = (notification[:notification.index("    pub(crate) fn watch_clock(")]
                    + notification[notification.index("    pub(crate) fn subscribe("):])
    notification = once(notification, "notify_cancel(self.token);", """
            let valid=notify_is_valid_token(self.token);
            let code=notify_cancel(self.token);
            let gone=!notify_is_valid_token(self.token);
            assert!(balanced(code,valid && gone));
            DROPS.set(DROPS.get()+1);""")
    harness = health_cost.HARNESS.split("fn exercise(")[0]
    harness = once(harness, "Readable(&'a Notification)", "Readable(BorrowedFd<'a>)")
    harness = harness[:harness.index("struct Notification;")] + harness[harness.index("struct Clients;"):]
    return (health_cost.instrument(False) + harness + IDLE + r"""
use std::os::fd::{BorrowedFd,AsFd,AsRawFd};
// Darwin SDK layouts, no external crates in this private pilot.
mod libc {
    pub use std::ffi::{c_int,c_char,c_void};
    pub const O_NONBLOCK:i32=4;
    pub const F_GETFL:i32=3;
    pub const F_SETFL:i32=4;
    pub const PROC_PIDLISTFDS:i32=1;
    #[repr(C)] pub struct proc_fdinfo {fd:i32,kind:u32}
    unsafe extern "C" {
        pub fn fcntl(fd:i32,action:i32,...)->i32;
        pub fn read(fd:i32,buffer:*mut c_void,length:usize)->isize;
        pub fn __error()->*mut i32;
        pub fn proc_pidinfo(pid:i32,kind:i32,arg:u64,buffer:*mut c_void,size:i32)->i32;
    }
}
unsafe extern "C" { fn notify_is_valid_token(token:i32)->bool; }
thread_local! {
    static SUBSCRIPTIONS:Cell<usize>=const {Cell::new(0)};
    static DROPS:Cell<usize>=const {Cell::new(0)};
}
fn balanced(code:u32,transition:bool)->bool {
    code==0 && transition
}
fn fds()->u32 {
    fd_count(std::process::id() as i32,1024,&mut Vec::new()).expect("ambiguous fd count")
}
fn clean(expected:usize,baseline:u32)->bool {
    SUBSCRIPTIONS.get()==expected && DROPS.get()==expected && fds()==baseline
}
fn watch_power()->io::Result<Notification> {
    let changes=Notification::subscribe(c"self.aether.health.cleanup")?;
    SUBSCRIPTIONS.set(SUBSCRIPTIONS.get()+1);
    // SAFETY: this is the private, live descriptor borrowed from libnotify.
    let flags=unsafe{libc::fcntl(changes.as_fd().as_raw_fd(),libc::F_GETFL)};
    assert!(flags>=0 && flags & libc::O_NONBLOCK != 0);
    Ok(changes)
}
""" + notification + function(events,"set_nonblocking") + function(events,"read_pipe")
            + next(line for line in usage.splitlines() if line.startswith("const MAX_FD_TABLE_SLOTS:"))
            + function(usage,"fd_count_from_bytes") + function(usage,"fd_count"))


class HealthCleanup(unittest.TestCase):
    def test_native_cancel(self):
        pilot(native() + r"""
fn main() {
    let cold = fds();
    drop(watch_power().unwrap());
    let baseline = fds();
    assert_eq!(cold, baseline);
    assert!(clean(1,baseline));
    assert!(!balanced(1,true));
    assert!(!balanced(0,false));
    assert!(!clean(2,baseline));
    assert!(!clean(1,baseline+1));
    let mut s=Observed::new(Health::new(&Clients), |_| {});
    s.health.read=||Err(io::ErrorKind::Interrupted.into());
    assert_eq!(call(&mut s,1,Some(7)),EX_SERVICE_SPECIFIC);
    idle(&s.health);
    assert!(clean(2,baseline));
    s.health.read=PowerSource::read;
    assert_eq!(call(&mut s,1,Some(7)),0);
    let active=fds();
    assert!(active>baseline);
    for h in [7,8] {
        assert_eq!(call(&mut s,1,Some(h)),0);
        assert_eq!(fds(),active);
    }
    s.died(7);
    s.died(7);
    assert_eq!(fds(),active);
    assert_eq!(s.snapshot().consumers,1);
    assert_eq!(DROPS.get(),2);
    s.died(8);
    idle(&s.health);
    assert!(clean(3,baseline));
    assert_eq!(call(&mut s,1,Some(9)),0);
    assert_eq!(fds(),active);
    assert_eq!(call(&mut s,2,Some(9)),0);
    idle(&s.health);
    assert_eq!(s.snapshot().generation,2);
    assert!(clean(4,baseline));
    assert_eq!(WORK.with_borrow(|w|w.released.clone()),[(7,true),(8,true),(9,false)]);
    println!("cancel_ok=4 balances=4 active_delta={}",active-baseline);
}
""")

    def test_forget(self):
        bridge = BASE / "binder/bridge"
        lifecycle = (bridge / "lifecycle.rs").read_text()
        methods = lifecycle[lifecycle.index("    pub(super) fn unpin("):lifecycle.rindex("}")]
        limit = next(line for line in (bridge / "mod.rs").read_text().splitlines()
                     if line.startswith("const MAX_PINS:"))
        pilot(remote() + limit + r"""
mod pair {
    use super::{HostService, MAX_PINS};
    use std::{collections::BTreeMap, io::{self, ErrorKind}};
    #[derive(Default)]
    struct Table { pinned:BTreeMap<u32,u32> }
    struct Bridge { domain:HostService }
    impl Bridge {
""" + methods + r"""
    }
    pub fn check() {
        let mut table=Table::default();
        let failed=Bridge { domain:HostService { fault:'w', ..Default::default() } };
        assert_eq!(failed.pin(&mut table,7).unwrap_err().kind(),ErrorKind::NotConnected);
        assert!(table.pinned.is_empty());
        assert_eq!(failed.domain.order.borrow().as_str(),"rwl");
        let bridge=Bridge { domain:HostService::default() };
        bridge.pin(&mut table,7).unwrap();
        bridge.pin(&mut table,7).unwrap();
        assert_eq!(table.pinned[&7],2);
        assert_eq!(bridge.domain.order.borrow().as_str(),"rw");
        table.pinned.insert(7,u32::MAX);
        assert_eq!(bridge.pin(&mut table,7).unwrap_err().kind(),ErrorKind::WouldBlock);
        assert_eq!(table.pinned[&7],u32::MAX);
        table.pinned.remove(&7);
        bridge.unpin(7,true).unwrap();
        assert_eq!(bridge.domain.order.borrow().as_str(),"rwaul");
        table.pinned.extend((10..10+MAX_PINS as u32).map(|h|(h,1)));
        assert_eq!(bridge.pin(&mut table,7).unwrap_err().kind(),ErrorKind::WouldBlock);
        assert_eq!(bridge.domain.order.borrow().as_str(),"rwaul");
    }
}
fn main() {
    pair::check();
    for cookie in [0, 1u64 << 40, u64::MAX] {
        let peer = HostService { cookie:Some(cookie), ..Default::default() };
        peer.watch(7,cookie).unwrap();
        peer.forget(7,cookie,true).unwrap();
        assert_eq!(peer.order.borrow().as_str(),"rwaul");
        let failed = HostService { fault:'b', cookie:Some(cookie), ..Default::default() };
        assert_eq!(failed.watch(7,cookie).unwrap_err().kind(),io::ErrorKind::BrokenPipe);
        assert_eq!(failed.order.borrow().as_str(),"rwl");
    }
}
""")
        for path in ("bridge/lifecycle.rs", "host_service/registration.rs"):
            source = (BASE / "binder" / path).read_text()
            self.assertIn(".retain_and_watch(", source)
            self.assertIn(".unwatch_and_release(", source)
            self.assertNotIn(".death_notification(", source)
        pilot(remote() + r"""
fn main() {
    for (fault,died,order,retained,watched) in [
        ('-',false,"rwnul",false,false),
        ('-',true, "rwnaul",false,false),
        ('a',true, "rwna",true,true),
        ('u',true, "rwnau",true,true),
        ('u',false,"rwnu",true,true),
        ('l',false,"rwnul",true,false),
        ('l',true, "rwnaul",true,false),
        ('w',false,"rwl",false,false),
        ('r',false,"r",false,false),
    ] {
        let peer=HostService{fault,..Default::default()};
        let mut events=Vec::new();
        let mut s=Observed::new(Health::new(&peer),|e|events.push(e));
        let status=call(&mut s,1,Some(7));
        let denied=matches!(fault,'w'|'r');
        if denied { assert_eq!(status,EX_SERVICE_SPECIFIC); }
        else {
            assert_eq!(status,0);
            if died { s.died(7); s.died(7); }
            else { assert_eq!(call(&mut s,2,Some(7)),0); }
        }
        assert_eq!(call(&mut s,2,Some(7)),EX_ILLEGAL_ARGUMENT);
        idle(&s.health);
        assert_eq!(&*peer.order.borrow(),order);
        assert_eq!(peer.duplicates.get(),usize::from(died));
        assert_eq!((peer.retained.get(),peer.watched.get()), (retained,watched));
        assert_eq!(s.snapshot().resources,0);
        assert_eq!(s.snapshot().generation,u64::from(!denied));
        assert_eq!(WORK.with(RefCell::take).dropped,1);
        drop(s);
        assert_eq!(events.len(),if denied {1} else {3});
    }
    println!("forget_success=2 forget_failure=5 watch_failure=2");
}
""")
