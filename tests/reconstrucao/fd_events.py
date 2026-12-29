"""AET-241. Isolate Darwin waits from process signal disposition tests."""
import unittest

from .rights_cost import MAC, probe
from .selecao import function, pilot


class FdEvents(unittest.TestCase):
    def test_wait_capacity(self):
        probe(r"""
    use std::time::Duration;
    let queue=fd_events::ReadQueue::new()?;
    let zero=Some(Duration::ZERO);
    let caps=[1,2,5,16,17,1024];
    let mut costs=[[0;4];6];
    queue.change(rx.as_fd(),Some(11))?;
    for (i,&n) in caps.iter().enumerate() {
        FRESH.store(0,Relaxed);
        GROW.store(0,Relaxed);
        let batch=queue.wait(n,zero)?;
        costs[i][0]=FRESH.load(Relaxed);
        costs[i][1]=GROW.load(Relaxed);
        assert!(batch.is_empty());
    }
    (&tx).write_all(&[1])?;
    for (i,&n) in caps.iter().enumerate() {
        FRESH.store(0,Relaxed);
        GROW.store(0,Relaxed);
        let batch=queue.wait(n,zero)?;
        costs[i][2]=FRESH.load(Relaxed);
        costs[i][3]=GROW.load(Relaxed);
        assert_eq!(batch.len(),1);
        let item=&batch[0];
        assert_eq!(item.token,11);
        assert!(!item.write && !item.error && !item.failed && !item.hangup);
    }
    let (watch,revoke)=UnixStream::pair()?;
    queue.change(watch.as_fd(),Some(22))?;
    drop(revoke);
    let one=queue.wait(1,zero)?;
    assert_eq!(one.len(),1);
    let both=queue.wait(2,Some(Duration::from_secs(1)))?;
    assert_eq!(both.len(),2);
    assert!(both.iter().any(|e|e.token==11&&!e.error));
    assert!(both.iter().any(|e|e.token==22&&e.hangup));
    queue.forget(watch.as_fd());
    queue.change(rx.as_fd(),Some(33))?;
    let after=queue.wait(16,zero)?;
    assert_eq!(after.len(),1);
    assert_eq!(after[0].token,33);
    assert!(queue.wait(0,zero)?.is_empty());
    assert_eq!(queue.wait(17,zero)?[0].token,33);
    eprintln!("fresh/grow empty, fresh/grow ready: {costs:?}");
    assert_eq!(&costs[..4],&[[0,0,1,0];4]);
    for cost in &costs[4..] {
        assert_eq!((cost[0],cost[1],cost[3]),(1,0,0));
        assert!(cost[2]<=2);
    }
    // usize::MAX also exceeds Vec's representable layout: no huge allocation.
    let error=queue.wait(usize::MAX,zero).err().expect("unrepresentable capacity");
    assert_eq!(error.kind(),io::ErrorKind::InvalidInput);
""")

    def test_signal_rollback(self):
        source = (MAC / "session_control.rs").read_text()
        signals = source[source.index("struct Signals"):source.index("fn checked(")]
        signals += ("\nmod fd_events { use super::*; use std::os::fd::BorrowedFd;\n"
                    + function((MAC / "fd_events.rs").read_text(), "register") + "\n}\n")
        pilot(r"""
#![allow(non_camel_case_types)]
use std::{io,os::fd::{AsFd,OwnedFd,AsRawFd},sync::{Mutex,atomic::{AtomicBool,Ordering}}};
const INITIAL:[usize;3]=[11,12,13];
static HANDLERS:Mutex<[usize;3]>=Mutex::new(INITIAL);
static FAIL:Mutex<Option<(usize,bool)>>=Mutex::new(None);
static CHANGES:Mutex<[usize;3]>=Mutex::new([0;3]);
mod libc {
    use super::*;
    pub type c_int=i32;
    pub type sighandler_t=usize;
    pub const SIGINT:i32=2;
    pub const SIGHUP:i32=1;
    pub const SIGTERM:i32=15;
    pub const SIG_IGN:usize=1;
    pub const SIG_DFL:usize=0;
    pub const SIG_ERR:usize=usize::MAX;
    pub const SA_RESTART:i32=2;
    #[derive(Clone,Copy)]
    pub struct sigaction {pub sa_sigaction:usize,pub sa_mask:u32,pub sa_flags:i32}
    pub unsafe fn sigaction(s:i32,next:*const sigaction,old:*mut sigaction)->i32 {
        // Keep the original injected failures, errno writes and change counts.
        // Full disposition fields are covered by signal_restore.
        let before=unsafe { signal(s,(*next).sa_sigaction) };
        if before==SIG_ERR { return -1 }
        if !old.is_null() {
            unsafe { old.write(sigaction {sa_sigaction:before,sa_mask:0,sa_flags:0}) }
        }
        0
    }
    pub unsafe fn raise(_:i32)->i32 { panic!("no forced delivery in registration probe") }
    pub const EVFILT_SIGNAL:i16=-6;
    pub const EV_ADD:u16=1;
    pub const EV_CLEAR:u16=32;
    pub struct kevent {
        pub ident:usize,pub filter:i16,pub flags:u16,pub fflags:u32,
        pub data:isize,pub udata:*mut std::ffi::c_void
    }
    unsafe extern "C" {
        #[cfg_attr(target_os="linux",link_name="__errno_location")]
        fn __error()->*mut i32;
    }
    fn errno(value:i32) {
        // SAFETY: only this thread's own errno slot.
        unsafe { *__error()=value; }
    }
    pub unsafe fn kevent(_:i32,change:*const kevent,n:i32,_:*mut kevent,
                         count:i32,_:*const ())->i32 {
        assert!(TAKEN.load(Ordering::Acquire));
        assert_eq!((n,count),(1,0));
        // SAFETY: the extracted registration supplies one live change.
        let change=unsafe { &*change };
        assert_eq!((change.filter,change.flags),(EVFILT_SIGNAL,EV_ADD|EV_CLEAR));
        let i=ENDING.iter().position(|&s|s==change.ident as i32).unwrap();
        if *FAIL.lock().unwrap()==Some((i,false)) {errno(5);return -1}
        0
    }
    pub unsafe fn signal(s:i32,value:usize)->usize {
        assert!(TAKEN.load(Ordering::Acquire));
        let i=ENDING.iter().position(|&n|n==s).unwrap();
        if value==SIG_ERR {
            // Count the forbidden restoration attempt as a failed operation.
            CHANGES.lock().unwrap()[i]+=1;
            errno(22);
            return SIG_ERR;
        } else if value==INITIAL[i] {
            errno(22); // Cleanup may change the caller's errno.
        } else {
            assert_ne!(value,SIG_DFL);
            assert_eq!(value==SIG_IGN,i<2);
            if *FAIL.lock().unwrap()==Some((i,true)) {errno(13);return SIG_ERR}
        }
        CHANGES.lock().unwrap()[i]+=1;
        std::mem::replace(&mut HANDLERS.lock().unwrap()[i],value)
    }
}
""" + signals + r"""
fn main()->io::Result<()> {
    let queue=OwnedFd::from(std::fs::File::open("/dev/null")?);
    let mut broken=Vec::new();
    for signal in [false,true] {
        for index in 0..3 {
            *FAIL.lock().unwrap()=Some((index,signal));
            *CHANGES.lock().unwrap()=[0;3];
            let error=Signals::take(&queue).err().and_then(|e|e.raw_os_error());
            let changes=*CHANGES.lock().unwrap();
            let restored=*HANDLERS.lock().unwrap()==INITIAL;
            let taken=TAKEN.load(Ordering::Acquire);
            if error!=Some(if signal {13}else{5}) || taken || !restored
                || changes!=std::array::from_fn(|i| if i<index {2}else{0}) {
                broken.push((signal,index,error,taken,restored,changes));
                // Isolate the next fault even if the current one leaked state.
                TAKEN.store(false,Ordering::Release);
                *HANDLERS.lock().unwrap()=INITIAL;
            }
        }
    }
    *FAIL.lock().unwrap()=None;
    for _ in 0..2 {
        *CHANGES.lock().unwrap()=[0;3];
        let owner=Signals::take(&queue)?.unwrap();
        assert!(Signals::take(&queue)?.is_none());
        assert_eq!(*CHANGES.lock().unwrap(),[1;3]);
        drop(owner);
        assert_eq!(*CHANGES.lock().unwrap(),[2;3]);
        assert_eq!(*HANDLERS.lock().unwrap(),INITIAL);
        assert!(!TAKEN.load(Ordering::Acquire));
    }
    assert!(broken.is_empty(),"incomplete rollback {broken:?}");
    Ok(())
}
""")
