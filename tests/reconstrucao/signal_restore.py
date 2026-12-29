"""Synthetic Darwin dispositions. No host signal, handler, kqueue, FIFO or guest."""
import unittest

from .selecao import ROOT, function, pilot


def check(case):
    source = (ROOT / "src/platforms/macos/session_control.rs").read_text()
    signals = source[source.index("struct Signals"):source.index("fn checked(")]
    signals += ("\nmod fd_events { use super::*; use std::os::fd::BorrowedFd;\n"
                + function((ROOT / "src/platforms/macos/fd_events.rs").read_text(), "register") + "\n}\n")
    request = source[source.index("    pub(crate) fn request("):source.index("impl AsFd for SessionControl")]
    pilot(MOCK + signals + CONTROL + request + CASES + "\nfn main() { " + case + "(); }\n")


class SignalRestore(unittest.TestCase):
    def test_full_disposition(self):
        check("full")

    def test_partial_registration(self):
        check("partial")

    def test_restore_failure(self):
        check("failure")

    def test_escalation_owner(self):
        check("owner")

    def test_escalation_failure(self):
        check("delivery_error")


MOCK = r"""
use std::{io,os::fd::{AsFd, AsRawFd, OwnedFd},sync::{Mutex,atomic::{AtomicBool, AtomicI32, Ordering}}};

const INITIAL:[libc::sigaction;3]=[
    libc::sigaction{sa_sigaction:10,sa_mask:0x20,sa_flags:0x40},
    libc::sigaction{sa_sigaction:11,sa_mask:0x10,sa_flags:0x01},
    libc::sigaction{sa_sigaction:12,sa_mask:0x80,sa_flags:0x42}
];
static STATE:Mutex<[libc::sigaction;3]>=Mutex::new(INITIAL);
static EVENTS:Mutex<Vec<(char,usize,bool)>>=Mutex::new(Vec::new());
static FAIL:Mutex<Option<(char,usize)>>=Mutex::new(None);
static REFUSE_RESTORE:Mutex<Option<usize>>=Mutex::new(None);
static NEXT:AtomicI32=AtomicI32::new(0);
fn index(s:i32)->usize { ENDING.iter().position(|&v|v==s).unwrap() }
fn event(k:char,i:usize) {
    EVENTS.lock().unwrap().push((k,i,TAKEN.load(Ordering::Acquire)));
}
fn history()->Vec<(char,usize,bool)> { std::mem::take(&mut *EVENTS.lock().unwrap()) }

#[allow(non_camel_case_types)]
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
    pub const SA_RESTART:i32=0x02;
    pub const EVFILT_SIGNAL:i16=-6;
    pub const EV_ADD:u16=1;
    pub const EV_CLEAR:u16=32;
    #[derive(Clone,Copy,Debug,PartialEq)]
    pub struct sigaction {pub sa_sigaction:usize,pub sa_mask:u32,pub sa_flags:i32}
    pub struct timespec {pub tv_sec:i64,pub tv_nsec:i64}
    pub struct kevent {
        pub ident:usize,pub filter:i16,pub flags:u16,pub fflags:u32,
        pub data:isize,pub udata:*mut std::ffi::c_void
    }
    unsafe extern "C" {
        #[cfg_attr(target_os="linux",link_name="__errno_location")]
        fn __error()->*mut i32;
    }
    fn error(code:i32)->i32 {
        // Only the synthetic executable's calling thread sees this errno.
        unsafe { *__error()=code; }
        -1
    }
    pub unsafe fn kevent(_:i32,change:*const kevent,n:i32,out:*mut kevent,
                         count:i32,_:*const timespec)->i32 {
        if n==1 {
            assert_eq!(count,0);
            let change=unsafe { &*change };
            let i=index(change.ident as i32);
            assert_eq!((change.filter,change.flags),(EVFILT_SIGNAL,EV_ADD|EV_CLEAR));
            event('k',i);
            if *FAIL.lock().unwrap()==Some(('k',i)) {return error(5)}
            return 0;
        }
        assert_eq!((n,count),(0,1));
        let s=NEXT.swap(0,Ordering::Relaxed);
        if s==0{return 0}
        unsafe { out.write(kevent{ident:s as usize,filter:EVFILT_SIGNAL,flags:0,
                                   fflags:0,data:1,udata:std::ptr::null_mut()}); }
        1
    }
    pub unsafe fn sigaction(s:i32,next:*const sigaction,old:*mut sigaction)->i32 {
        let i=index(s);
        let mut states=STATE.lock().unwrap();
        let prior=states[i];
        if !next.is_null(){
            let new=unsafe{*next};
            let op=if new.sa_sigaction==INITIAL[i].sa_sigaction {'r'}
                else if new.sa_sigaction==SIG_DFL {'d'} else {'i'};
            event(op,i);
            if *FAIL.lock().unwrap()==Some((op,i)) {return error(13)}
            if op=='r' {
                if *REFUSE_RESTORE.lock().unwrap()==Some(i){return error(22)}
                error(12); // A cleanup call may overwrite errno even on success.
            }
            states[i]=new;
        }
        if !old.is_null(){unsafe{old.write(prior)}}
        0
    }
    // Red models Apple's signal() with no siginterrupt override.
    pub unsafe fn signal(s:i32,value:usize)->usize {
        let new=sigaction{sa_sigaction:value,sa_mask:0,sa_flags:SA_RESTART};
        let mut old=std::mem::MaybeUninit::uninit();
        if unsafe{sigaction(s,&new,old.as_mut_ptr())}!=0 {return SIG_ERR}
        unsafe{old.assume_init()}.sa_sigaction
    }
    pub unsafe fn raise(s:i32)->i32 {
        let i=index(s);
        event('a',i);
        if *FAIL.lock().unwrap()==Some(('a',i)){return error(11)}
        0 // Successful, deferred delivery. No system signal is sent.
    }
}
"""

CONTROL = r"""
#[derive(Debug,Clone,Copy,PartialEq)]
enum Request {Show,Close}
struct SessionControl {
    fifo:io::Cursor<Vec<u8>>,
    queue:OwnedFd,
    closing:bool,
    signals:Option<Signals>,
}
impl SessionControl {
"""

CASES = r"""
fn queue()->OwnedFd {std::fs::File::open("/dev/null").unwrap().into()}
fn open()->SessionControl {
    let queue=queue();
    let signals=Signals::take(&queue).unwrap();
    assert!(signals.is_some());
    SessionControl {fifo:io::Cursor::new(vec![]),queue,closing:false,signals}
}
fn restored(items:&[(char,usize,bool)])->Vec<usize> {
    items.iter().filter(|x|x.0=='r').map(|x|x.1).collect()
}
fn full() {
    for _ in 0..2 {
        let session=open();
        std::thread::spawn(||assert!(Signals::take(&queue()).unwrap().is_none())).join().unwrap();
        for (i,action) in STATE.lock().unwrap().iter().enumerate() {
            assert_eq!(action.sa_mask,0);
            assert_eq!(action.sa_flags,libc::SA_RESTART);
            assert_eq!(action.sa_sigaction==libc::SIG_IGN,i<2);
            assert_ne!(action.sa_sigaction,libc::SIG_DFL);
        }
        drop(session);
        let ops=history();
        assert_eq!(ops.len(),9);
        assert!(ops.iter().all(|op|op.2));
        assert_eq!(*STATE.lock().unwrap(),INITIAL);
        assert_eq!(restored(&ops),[2,1,0]);
        assert!(!TAKEN.load(Ordering::Acquire));
    }
}
fn partial() {
    for op in ['k','i'] {for failed in 0..3 {
        *FAIL.lock().unwrap()=Some((op,failed));
        let error=Signals::take(&queue()).err().unwrap();
        assert_eq!(error.raw_os_error(),Some(if op=='k'{5}else{13}));
        let ops=history();
        assert_eq!(restored(&ops),(0..failed).rev().collect::<Vec<_>>());
        assert_eq!(*STATE.lock().unwrap(),INITIAL);
        assert!(!TAKEN.load(Ordering::Acquire));
    }}
    *FAIL.lock().unwrap()=None;
    drop(open());
    assert_eq!(*STATE.lock().unwrap(),INITIAL);
}
fn failure() {
    *FAIL.lock().unwrap()=Some(('k',2));
    *REFUSE_RESTORE.lock().unwrap()=Some(1);
    let error=Signals::take(&queue()).err().unwrap();
    assert_eq!(error.raw_os_error(),Some(5));
    *FAIL.lock().unwrap()=None;
    *REFUSE_RESTORE.lock().unwrap()=None;
    let ops=history();
    assert!(Signals::take(&queue()).is_err(),"contaminated process reused");
    assert!(history().is_empty());
    assert_eq!(restored(&ops),[1,0]);
    assert_eq!(STATE.lock().unwrap()[0],INITIAL[0]);
}
fn closing(i:usize)->SessionControl {
    let mut session=open();
    history();
    NEXT.store(ENDING[i],Ordering::Relaxed);
    assert_eq!(session.request().unwrap(),Some(Request::Close));
    assert!(history().is_empty());
    NEXT.store(ENDING[i],Ordering::Relaxed);
    session
}
fn owner() {
    let mut session=closing(1);
    assert_eq!(session.request().unwrap(),Some(Request::Close));
    drop(session);
    let ops=history();
    assert!(ops.contains(&('d',1,true)) && ops.contains(&('a',1,true)),"lost ownership: {ops:?}");
    assert_eq!(restored(&ops),[2,0]);
    let state=*STATE.lock().unwrap();
    assert_eq!((state[0],state[1].sa_sigaction,state[2]),(INITIAL[0],libc::SIG_DFL,INITIAL[2]));
    assert!(!TAKEN.load(Ordering::Acquire));
}
fn delivery_error() {
    for (op,errno) in [('d',13),('a',11)] {
        let mut session=closing(2);
        *FAIL.lock().unwrap()=Some((op,2));
        assert_eq!(session.request().unwrap_err().raw_os_error(),Some(errno));
        *FAIL.lock().unwrap()=None;
        drop(session);
        let ops=history();
        assert_eq!(ops.contains(&('a',2,true)),op=='a');
        assert_eq!(restored(&ops),[2,1,0]);
        assert_eq!(*STATE.lock().unwrap(),INITIAL);
        drop(open());
    }
}
"""
