"""Exercise PacketStream framing with scripted transport progress, not elapsed time."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot


def run(case):
    source = (ROOT / "src/platforms/macos/packet_stream.rs").read_text().split("#[cfg(test)]")[0]
    # Keep the real state machine and mutexes. Substitute only its external
    # dependencies. Instants are scripted so expiration needs no sleep.
    source = source.replace("time::{Duration, Instant},", "time::Duration,")
    pilot(FRESH_COUNTER + TRANSPORT + "\nmod packet {\n" + source + r"""
use super::{Instant, libc, Mode, CLOCK, FRESH, MODE, POLLS};
pub(super) fn run() {
    let (left, _right) = UnixStream::pair().unwrap();
    let socket = PacketStream::new(left).unwrap();
    let trace = &socket.stream;
""" + case + "\n}\n}\nfn main(){packet::run()}\n")


TRANSPORT = r"""
use std::{cell::{Cell,RefCell}, io, os::fd::{AsFd,BorrowedFd}, time::Duration};

mod libc {pub const EMSGSIZE:i32=40;}

#[derive(Copy,Clone,PartialEq,Eq)]
enum Mode { Full, Reject, Partial, Zero, Expire, Interrupt, Fail }
thread_local! {
    static MODE:Cell<Mode>=const {Cell::new(Mode::Full)};
    static CLOCK:Cell<u32>=const {Cell::new(0)};
    static POLLS:Cell<u32>=const {Cell::new(0)};
}
struct Instant(Duration);
impl Instant {
    fn now()->Self {
        let tick=CLOCK.get();
        CLOCK.set(tick+1);
        Self(Duration::from_millis(if tick==0 {0} else if MODE.get()==Mode::Expire {2000} else {50}))
    }
    fn saturating_duration_since(&self,start:Self)->Duration{self.0.saturating_sub(start.0)}
}
impl std::ops::Add<Duration> for Instant {
    type Output=Self;
    fn add(self,d:Duration)->Self{Self(self.0+d)}
}
mod fd_events {
    use super::*;
    pub struct Interest<'a>{pub fd:BorrowedFd<'a>,pub read:bool,pub write:bool}
    pub fn poll_one(item:Interest<'_>,timeout:Option<Duration>)->io::Result<()> {
        assert!(!item.read && item.write);
        assert_eq!(timeout,Some(Duration::from_millis(1950)));
        POLLS.set(POLLS.get()+1);
        if MODE.get()==Mode::Interrupt {Err(io::ErrorKind::Interrupted.into())} else {Ok(())}
    }
}
mod unix_stream {
    use super::*;
    use std::{fs::File,os::unix::net::UnixStream};
    pub struct Received {pub count:usize,pub files:Vec<File>,pub control_truncated:bool}
    pub struct Connected {
        socket:UnixStream,
        pub requested:Cell<i32>,
        pub first:Cell<u32>,pub rest:Cell<u32>,pub closed:Cell<u32>,pub rights:Cell<usize>,
        pub bytes:RefCell<Vec<u8>>,
    }
    impl AsFd for Connected {
        fn as_fd(&self)->BorrowedFd<'_>{self.socket.as_fd()}
    }
    impl Connected {
        pub fn new(socket:UnixStream)->io::Result<Self>{
            Ok(Self{socket,requested:Cell::new(0),first:Cell::new(0),rest:Cell::new(0),closed:Cell::new(0),
                    rights:Cell::new(0),bytes:RefCell::new(Vec::with_capacity(4100))})
        }
        pub fn set_send_low_water(&self,_:i32)->io::Result<()>{Ok(())}
        pub fn set_buffer(&self,send:bool,size:i32)->io::Result<()>{
            assert!(send);
            self.requested.set(size);
            if MODE.get()==Mode::Fail {Err(io::ErrorKind::PermissionDenied.into())} else {Ok(())}
        }
        pub fn receive(&self,_:&mut[u8],_:bool,_:bool)->io::Result<Received>{unreachable!()}
        pub fn shutdown(&self,direction:std::net::Shutdown)->io::Result<()>{
            assert_eq!(direction,std::net::Shutdown::Both);
            self.closed.set(self.closed.get()+1);
            if MODE.get()==Mode::Interrupt {Err(io::ErrorKind::PermissionDenied.into())} else {Ok(())}
        }
        pub fn send_files(&self,data:&[u8],files:&[BorrowedFd<'_>])->io::Result<usize>{
            self.first.set(self.first.get()+1);
            self.rights.set(files.len());
            self.rest.set(0);
            self.bytes.borrow_mut().clear();
            if MODE.get()==Mode::Reject{return Err(io::ErrorKind::WouldBlock.into())}
            let sent=if MODE.get()==Mode::Full {data.len()} else {2};
            self.bytes.borrow_mut().extend_from_slice(&data[..sent]);
            Ok(sent)
        }
        pub fn send(&self,data:&[u8])->io::Result<usize>{
            self.rest.set(self.rest.get()+1);
            if self.rest.get()==1 {
                match MODE.get() {
                    Mode::Zero=>return Ok(0),
                    Mode::Fail=>return Err(io::ErrorKind::ConnectionReset.into()),
                    _=>return Err(io::ErrorKind::WouldBlock.into()),
                }
            }
            self.bytes.borrow_mut().extend_from_slice(data);
            Ok(data.len())
        }
    }
}
"""


class PacketCost(unittest.TestCase):
    def test_configured_capacity(self):
        run(r"""
    use std::num::NonZeroI32;
    let capacity = |size| NonZeroI32::new(size).unwrap();
    assert_eq!((socket.buffer(true), socket.buffer(false)), (None, None));
    assert_eq!(trace.requested.get(), 0);
    socket.set_buffer(false, capacity(256)).unwrap();
    assert_eq!(trace.requested.get(), 0);
    socket.set_buffer(true, capacity(2048)).unwrap();
    assert_eq!(trace.requested.get(), (HEADER + MAX_PACKET) as i32);
    assert_eq!((socket.buffer(true), socket.buffer(false)), (Some(2048), Some(256)));
    MODE.set(Mode::Fail);
    let error = socket.set_buffer(true, capacity(8192)).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(trace.requested.get(), 8192);
    assert_eq!((socket.buffer(true), socket.buffer(false)), (Some(2048), Some(256)));
    assert!(socket.sending.try_lock().is_ok());
    MODE.set(Mode::Full);
    socket.set_buffer(true, capacity(425984)).unwrap();
    assert_eq!(trace.requested.get(), 425984);
    assert_eq!(socket.buffer(true), Some(425984));
""")

    def test_frame_allocations(self):
        run(r"""
    let mut data=[0u8;4097];
    for (i,b) in data.iter_mut().enumerate(){*b=i as u8}
    socket.send(b"warm").unwrap();
    let mut counts=[0;7];
    for (slot,size) in counts.iter_mut().zip([0,1,52,216,252,253,4096]) {
        FRESH.store(0,Relaxed);
        let result=socket.send(&data[..size]);
        *slot=FRESH.load(Relaxed);
        assert_eq!(result.unwrap(),size);
        let bytes=trace.bytes.borrow();
        assert_eq!(&bytes[..4],&(size as u32).to_le_bytes());
        assert_eq!(&bytes[4..],&data[..size]);
    }
    assert_eq!(socket.send(&data).unwrap_err().raw_os_error(),Some(libc::EMSGSIZE));
    assert_eq!(trace.first.get(),8);
    assert_eq!(counts,[0,0,0,0,0,1,1]);
""")

    def test_complete_deadline(self):
        run(r"""
    let [a,b]=PacketStream::pair().unwrap();
    assert_eq!(a.send_files(b"x",&[_right.as_fd()]).unwrap(),1);
    assert_eq!(a.stream.rights.get(),1);
    assert_eq!(b.export_channel().unwrap_err().kind(),io::ErrorKind::PermissionDenied);
    let [c,d]=PacketStream::pair().unwrap();
    let _export=c.export_channel().unwrap();
    assert_eq!(d.send_files(b"x",&[_right.as_fd()]).unwrap_err().kind(),io::ErrorKind::PermissionDenied);
    assert_eq!(d.stream.first.get(),0);
    socket.try_send_record(b"one").unwrap();
    MODE.set(Mode::Reject);
    assert_eq!(socket.send(b"x").unwrap_err().kind(),io::ErrorKind::WouldBlock);
    assert_eq!(trace.closed.get(),0);
    let complete=CLOCK.replace(0);
    MODE.set(Mode::Partial);
    assert_eq!(socket.send(b"abc").unwrap(),3);
    assert_eq!(trace.bytes.borrow().as_slice(),b"\x03\0\0\0abc");
    assert_eq!((trace.rest.get(),CLOCK.get(),POLLS.get()),(2,2,1));
    CLOCK.set(0);
    MODE.set(Mode::Expire);
    assert_eq!(socket.send(b"x").unwrap_err().kind(),io::ErrorKind::BrokenPipe);
    assert_eq!((CLOCK.get(),POLLS.get(),trace.closed.get()),(2,1,1));
    assert_eq!(complete,0);
""")

    def test_zero_progress(self):
        run(r"""
    MODE.set(Mode::Zero);
    assert_eq!(socket.try_send_record(b"x").unwrap_err().kind(),io::ErrorKind::BrokenPipe);
    assert_eq!((trace.closed.get(),trace.rest.get(),POLLS.get()),(1,0,0));
    let (another, _peer)=UnixStream::pair().unwrap();
    let other=PacketStream::new(another).unwrap();
    assert_eq!(other.send(b"x").unwrap_err().kind(),io::ErrorKind::BrokenPipe);
    assert_eq!((other.stream.closed.get(),other.stream.rest.get(),POLLS.get()),(1,1,0));
    assert_eq!(other.stream.bytes.borrow().as_slice(),b"\x01\0");
""")

    def test_interrupted_suffix(self):
        run(r"""
    MODE.set(Mode::Interrupt);
    assert_eq!(socket.send(b"x").unwrap_err().kind(),io::ErrorKind::Interrupted);
    assert!(socket.sending.try_lock().is_ok());
    assert_eq!((trace.first.get(),trace.rest.get(),POLLS.get(),trace.closed.get()),(1,1,1,1));
    let (another, _peer)=UnixStream::pair().unwrap();
    let other=PacketStream::new(another).unwrap();
    MODE.set(Mode::Fail);
    assert_eq!(other.send(b"x").unwrap_err().kind(),io::ErrorKind::ConnectionReset);
    assert_eq!(other.stream.closed.get(),1);
""")
