"""Count table locks and lookups inside one Linux call. Fake table, no host I/O."""
import os
from pathlib import Path
import re
import unittest

from .constant_modules import UNIT_CONTRACT
from .selecao import ROOT, pilot

# A copy of an earlier revision reproduces the Red without touching the tree.
LINUX = Path(os.environ.get("AETHER_LINUX_COPY", ROOT / "src/subsystems/linux"))

TABLE = r"""
use std::{sync::{Arc,Mutex,MutexGuard,LockResult,atomic::{AtomicUsize,AtomicBool,Ordering::Relaxed}},os::fd::AsFd};
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Pending(pub &'static str);
pub static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
static LOG:Mutex<Vec<String>>=Mutex::new(Vec::new());
fn log(text:impl Into<String>){LOG.lock().unwrap().push(text.into())}
fn taken()->Vec<String>{std::mem::take(&mut LOG.lock().unwrap())}
pub struct Lock<T>(Mutex<T>,pub AtomicUsize);
impl<T> Lock<T>{
    pub const fn new(value:T)->Self{Self(Mutex::new(value),AtomicUsize::new(0))}
    pub fn lock(&self)->LockResult<MutexGuard<'_,T>>{
        self.1.fetch_add(1,Relaxed);
        self.0.try_lock().map_err(|_| panic!("nested lock"))
    }
    pub fn held(&self)->bool{self.0.try_lock().is_err()}
}
pub struct AddressSpace;
pub static SPACE:Lock<AddressSpace>=Lock::new(AddressSpace);
pub static FILES:Lock<Descriptors>=Lock::new(Descriptors);
const LIMIT:usize=1<<32;
impl AddressSpace{
    pub fn accessible(&self,at:usize,len:usize,_:bool)->Result<bool,Pending>{
        assert!(SPACE.held());
        Ok(at!=0 && at+len<=LIMIT)
    }
}
fn free(){assert!(!SPACE.held() && !FILES.held(),"blocking call under a table lock")}
#[derive(Clone,Copy,Debug,PartialEq)]
enum Kind{File,Path,Inet,Packets,Paired,Adopted,PipeRead,PipeWrite,Observer,Timer,Waiting,Ready,Proc,Null}
use Kind::*;
fn kind(fd:i32)->Option<Kind>{
    assert!(FILES.held());
    LOOKUPS.fetch_add(1,Relaxed);
    Some(match fd {0|3=>File,4=>Inet,5=>Packets,6=>Paired,7=>Adopted,8=>PipeRead,9=>PipeWrite,
        10=>Observer,11=>Timer,12=>Waiting,13=>Ready,14=>Proc,15=>Path,16=>Null,_=>return None})
}
pub struct Descriptors;
"""


def production(name, start, end):
    source = (LINUX / name).read_text()
    source = source[source.index(start):]
    return source[:source.index(end)]


def route():
    """The route of a socket call, when production has one."""
    source = (LINUX / "sockets/mod.rs").read_text()
    if "enum Route" not in source:
        return ""
    return production("sockets/mod.rs", "/// What a call on a socket acts on", "fn transport_error(")


# The table answers for every kind that is not a file with one lookup.
SOURCES = r"""
    pub mod timerfd{pub use super::eventfd::Timer;}
    impl super::Descriptors{
        pub(in super::linux) fn read_source(&self,fd:i32)->Option<file_syscalls::ReadSource>{
            use file_syscalls::ReadSource::*;use sockets::Route;
            Some(match kind(fd)?{
                Kind::Path=>return None,
                Kind::Inet=>Socket(Route::Inet((Arc::new(()),true))),
                Kind::Packets=>Socket(Route::Packets((Arc::new(()),true))),
                kind @ (Kind::Paired|Kind::Adopted)=>
                    Socket(Route::Stream(Arc::new(sockets::Endpoint{paired:kind==Kind::Paired}),true)),
                kind @ (Kind::PipeRead|Kind::PipeWrite)=>
                    Pipe(Arc::new(std::fs::File::open("pilot.rs").unwrap().into()),u32::from(kind==Kind::PipeWrite)),
                Kind::Observer=>Observer(Arc::new(inotify::Observer),false),
                Kind::Timer=>Timer(Arc::new(eventfd::Timer)),
                kind @ (Kind::Waiting|Kind::Ready)=>Counter(Arc::new(()),kind==Kind::Ready),
                Kind::File|Kind::Proc|Kind::Null=>Table,
            })
        }
    }
"""


def reader(case):
    body = production("file_syscalls/io.rs", "/// What one read moves", "pub(in super::super) fn private_unlink(")
    classified = "enum ReadSource" in body
    return "mod core {" + UNIT_CONTRACT + "}" + TABLE + r"""
impl Descriptors{
    pub fn is_file(&self,fd:i32)->bool{matches!(kind(fd),Some(File|Path))}
    pub fn readable(&self,fd:i32)->bool{kind(fd).is_some_and(|k|k!=Path)}
    pub fn resolve_io(&self,fd:i32)->Option<Arc<()>>{(kind(fd)==Some(File)).then(||Arc::new(()))}
    pub fn inet(&self,fd:i32)->Option<(Arc<()>,bool)>{(kind(fd)==Some(Inet)).then(||(Arc::new(()),true))}
    pub fn unix_packets(&self,fd:i32)->Option<(Arc<()>,bool)>{(kind(fd)==Some(Packets)).then(||(Arc::new(()),true))}
    pub fn unix_stream(&self,fd:i32)->Option<Arc<linux::sockets::Endpoint>>{
        let kind=kind(fd)?;
        matches!(kind,Paired|Adopted).then(||Arc::new(linux::sockets::Endpoint{paired:kind==Paired}))
    }
    pub fn fcntl(&self,fd:i32,_:u32)->Result<i64,Pending>{Ok(if kind(fd).is_some(){0}else{-9})}
    pub fn pipe_end(&self,fd:i32)->Option<(Arc<std::os::fd::OwnedFd>,u32)>{
        let kind=kind(fd)?;
        matches!(kind,PipeRead|PipeWrite).then(||(Arc::new(std::fs::File::open("pilot.rs").unwrap().into()),
            u32::from(kind==PipeWrite)))
    }
    pub fn observer(&self,fd:i32)->Result<Arc<linux::inotify::Observer>,i64>{
        if kind(fd)==Some(Observer){Ok(Arc::new(linux::inotify::Observer))}else{Err(-22)}
    }
    pub fn timer(&self,fd:i32)->Option<Arc<linux::eventfd::Timer>>{
        (kind(fd)==Some(Timer)).then(||Arc::new(linux::eventfd::Timer))
    }
    pub fn event_counter(&self,fd:i32)->Option<Arc<()>>{matches!(kind(fd),Some(Waiting|Ready)).then(||Arc::new(()))}
    pub fn nonblocking(&self,fd:i32)->bool{kind(fd)==Some(Ready)}
    pub fn materialize(&mut self,fd:i32,render:impl FnOnce(Node)->Result<Vec<u8>,Pending>)->Result<(),Pending>{
        if kind(fd)==Some(Proc){render(Node)?;}
        Ok(())
    }
    pub fn read(&mut self,fd:i32,bytes:&mut [u8],offset:Option<u64>,copy:impl FnOnce(&[u8])->bool)->Result<i64,Pending>{
        let Some(kind)=kind(fd) else{return Ok(-9)};
        assert!(copy(bytes));
        // The file ends 100 bytes into the third part.
        let n=match (kind,offset) {(File,Some(o)) if o>=2<<20=>100,(Adopted,_)=>return Ok(-22),_=>bytes.len()};
        log(format!("table {kind:?} {n} {offset:?}"));
        Ok(n as i64)
    }
}
pub struct Node;
impl Node{fn render(self,_:&mut AddressSpace)->Result<Vec<u8>,Pending>{log("render");Ok(Vec::new())}}
mod linux {
    use super::*;
    pub mod sockets{
        use super::super::*;
        const EBADF:i64=9;const ENOTSOCK:i64=88;const SOCK_NONBLOCK:u64=0o4000;const MAX_PAYLOAD:usize=1<<20;
        pub struct Endpoint{pub paired:bool}
        type Done=Result<i64,Pending>;
        fn say(who:&str,at:usize,len:u64)->Done{
            free();log(format!("{who} {at} {len}"));Ok(5)
        }
        pub mod inet{
            use super::*;
            pub type Found=(Arc<()>,bool);
            pub fn buffer(a:[u64;6],write:bool)->Option<Done>{
                assert!(!write);let found=FILES.lock().unwrap().inet(a[0] as i32)?;Some(exchange(&found,a,write))
            }
            pub fn exchange(_:&Found,a:[u64;6],_:bool)->Done{assert_eq!(a[3..],[0;3]);say("inet",a[1] as usize,a[2])}
        }
        pub mod packets{
            use super::*;
            pub type Socket=(Arc<()>,bool);
            pub fn try_read(fd:i32,at:usize,len:usize)->Option<Done>{
                let found=FILES.lock().unwrap().unix_packets(fd)?;Some(receive_buffer(&found,at,len,0))
            }
            pub fn receive_buffer(_:&Socket,at:usize,len:usize,flags:u64)->Done{assert_eq!(flags,0);say("packets",at,len as u64)}
        }
        pub fn pair_io(fd:i32,at:usize,len:u64,flags:u64,write:bool)->Option<Done>{
            let (stream,waits)={
                let files=FILES.lock().unwrap();
                let stream=files.unix_stream(fd).filter(|s|s.paired)?;
                (stream,files.fcntl(fd,3).ok()?&0o4000==0)
            };
            Some(pair_transfer(&stream,waits,at,len,flags,write))
        }
        fn pair_transfer(_:&Endpoint,waits:bool,at:usize,len:u64,flags:u64,write:bool)->Done{
            assert!(waits&&flags==0&&!write);say("pair",at,len)
        }
""" + route() + r"""
    }
    pub mod inotify{
        use super::super::*;
        pub const NONBLOCK:u32=0o4000;
        pub struct Observer;
        impl Observer{pub fn read(&self,_:usize,len:usize,nonblock:bool)->Result<i64,Pending>{
            free();assert!(!nonblock);log(format!("observer {len}"));Ok(5)}}
    }
    pub mod fd_events{
        use super::super::*;
        pub fn read_pipe(_:std::os::fd::BorrowedFd<'_>,_:usize,len:usize)->Result<i64,Pending>{
            free();log(format!("pipe {len}"));Ok(5)}
    }
    pub mod eventfd{
        use super::super::*;
        pub struct Timer;pub type Counter=();
        impl Timer{pub fn read(&self,_:usize)->Result<i64,Pending>{free();log("timer");Ok(8)}}
        pub fn wait_read(_:&(),_:usize)->Result<i64,Pending>{free();log("counter wait");Ok(8)}
    }
    pub mod streams{
        use super::super::*;
        pub fn read_stdin(_:&(),_:usize,len:usize)->Result<i64,Pending>{free();log(format!("stdin {len}"));Ok(5)}
    }
    pub fn read(a:[u64;6],p:bool)->Result<i64,Pending>{file_syscalls::read(a,p)}
""" + (SOURCES if classified else "") + r"""
    mod file_syscalls{
        use super::super::*;
        const EBADF:i64=9;const EFAULT:i64=14;
        mod copy{pub unsafe fn write(_:usize,_:&[u8])->bool{assert!(super::SPACE.held()&&super::FILES.held());true}}
        mod io{
            use super::*;use std::os::fd::OwnedFd;
""" + body + r"""
        }
        pub(super) use io::*;
    }
}
fn run(fd:i32,at:u64,len:u64,offset:Option<u64>)->(Result<i64,Pending>,Vec<String>,[usize;3]){
    for n in [&LOOKUPS,&SPACE.1,&FILES.1]{n.store(0,Relaxed)}
    let result=linux::read([fd as u32 as u64,at,len,offset.unwrap_or(u64::MAX),0,0],offset.is_some());
    free();
    (result,taken(),[&LOOKUPS,&SPACE.1,&FILES.1].map(|n|n.load(Relaxed)))
}
fn main(){
""" + case + "\n}\n"


class SyscallLookups(unittest.TestCase):
    def test_read_contract(self):
        pilot(reader(r"""
    const BIG:u64=(2<<20)+500;
    let part=1<<20;
    // fd, address, length, offset: result, and who moved the bytes.
    for (fd,at,len,offset,result,events) in [
        (3,8,16,None,16,vec!["table File 16 None".to_string()]),
        (3,8,16,Some(4),16,vec!["table File 16 Some(4)".into()]),
        (3,8,16,Some(1<<63),-22,vec![]),
        (3,8,0,None,0,vec![]),
        (3,0,16,None,-14,vec![]),
        (15,8,16,None,-9,vec![]),
        (15,8,BIG,None,-9,vec![]),
        (99,8,16,None,-9,vec![]),
        (99,8,BIG,Some(0),-9,vec![]),
        (0,8,16,None,5,vec!["stdin 16".into()]),
        (0,8,16,Some(0),16,vec!["table File 16 Some(0)".into()]),
        (4,8,16,None,5,vec!["inet 8 16".into()]),
        (4,8,BIG,None,5,vec![format!("inet 8 {BIG}")]),
        (4,8,0,Some(0),0,vec![]),
        (5,8,16,None,5,vec!["packets 8 16".into()]),
        (5,8,BIG,None,5,vec![format!("packets 8 {part}")]),
        (6,8,0,None,5,vec!["pair 8 0".into()]),
        (6,8,BIG,None,5,vec![format!("pair 8 {part}")]),
        (7,8,16,None,-22,vec![]),
        (8,8,16,None,5,vec!["pipe 16".into()]),
        (8,8,BIG,None,5,vec![format!("pipe {part}")]),
        (8,8,16,Some(0),-29,vec![]),
        (8,0,16,None,-14,vec![]),
        (8,0,0,None,0,vec![]),
        (9,8,16,Some(0),-9,vec![]),
        (10,8,16,None,5,vec!["observer 16".into()]),
        (10,8,16,Some(0),-29,vec![]),
        (11,8,16,None,8,vec!["timer".into()]),
        (11,8,7,None,-22,vec![]),
        (11,0,8,None,-14,vec![]),
        (11,8,16,Some(0),-29,vec![]),
        (12,8,16,None,8,vec!["counter wait".into()]),
        (12,8,7,None,-22,vec![]),
        (13,8,16,None,16,vec!["table Ready 16 None".into()]),
        (13,8,16,Some(0),-29,vec![]),
        (14,8,16,None,16,vec!["render".into(),"table Proc 16 None".into()]),
        (14,0,16,None,-14,vec![]),
    ] {
        let (got,log,_)=run(fd,at,len,offset);
        assert_eq!((got,log),(Ok(result),events),"fd={fd} at={at} len={len} offset={offset:?}");
    }
    let (got,log,_)=run(3,8,BIG,Some(0));
    assert_eq!(got,Ok((2<<20)+100));
    assert_eq!(log.len(),3);
    let (got,log,_)=run(14,8,BIG,None);
    assert_eq!((got,log.len()),(Ok(part as i64),2));
"""))

    def test_read_looks_once(self):
        pilot(reader(r"""
    let mut costs=Vec::new();
    for fd in [3,4,5,6,8,13] {
        let (got,_,cost)=run(fd,8,16,None);
        assert!(got.unwrap()>0);
        costs.push((fd,cost));
    }
    println!("fd [lookups, SPACE, FILES] {costs:?}");
    // One table lock per call: nothing can reuse the number in between.
    assert!(costs.iter().all(|(_,cost)|cost[2]==1),"{costs:?}");
    // A file asks for its kind, its access and its bytes.
    assert_eq!(costs[0].1,[3,1,1]);
"""))


def sockets(case):
    old = "fn endpoint(" in (LINUX / "sockets/mod.rs").read_text()
    lookup = production("sockets/mod.rs", "fn endpoint(" if old else "/// What a call on a socket acts on", "fn transport_error(")
    calls = production("sockets/mod.rs", "pub(super) fn receive_from(", "fn wait(")
    message = production("sockets/mod.rs", "pub(super) fn message(", "    // libbase passes both truncation flags")
    source = r"""
const EBADF:i64=9;const EFAULT:i64=14;const ENOTSOCK:i64=88;const SOCK_NONBLOCK:u64=0o4000;const MAX_PAYLOAD:usize=1<<20;
const MSG_PEEK:u64=2;const MSG_DONTWAIT:u64=0x40;const MSG_WAITALL:u64=0x100;
type Done=Result<i64,Pending>;
pub struct Wire;
pub struct Received{count:usize}
impl Wire{
    fn receive(&self,_:&mut [u8],peek:bool,files:bool)->std::io::Result<Received>{
        // The adopted stream is nonblocking and reads under SPACE.
        assert!(!FILES.held()&&!files);log(format!("adopted peek={peek}"));Ok(Received{count:3})
    }
    fn receive_property_status(&self,_:&mut [u8])->std::io::Result<usize>{free();log("status");Ok(4)}
}
pub struct Endpoint{paired:bool,property:bool,connected:Wire}
impl Endpoint{fn is_property_service(&self)->bool{self.property}}
impl Descriptors{
    fn inet(&self,fd:i32)->Option<(Arc<()>,bool)>{(kind(fd)==Some(Inet)).then(||(Arc::new(()),true))}
    fn unix_packets(&self,fd:i32)->Option<(Arc<()>,bool)>{(kind(fd)==Some(Packets)).then(||(Arc::new(()),true))}
    fn unix_stream(&self,fd:i32)->Option<Arc<Endpoint>>{
        let kind=kind(fd)?;
        matches!(kind,Paired|Adopted).then(||Arc::new(Endpoint{paired:kind==Paired,property:kind==Adopted,connected:Wire}))
    }
    fn fcntl(&self,fd:i32,_:u32)->Result<i64,Pending>{Ok(if kind(fd).is_some(){0}else{-9})}
}
fn transport_error(_:std::io::Error)->Done{unreachable!()}
fn write_guest(_:&AddressSpace,_:usize,_:&[u8])->Result<bool,Pending>{assert!(SPACE.held());Ok(true)}
fn say(who:&str,write:bool,len:u64,flags:u64)->Done{free();log(format!("{who} write={write} {len} {flags:#x}"));Ok(5)}
mod inet{
    use super::*;
    pub type Found=(Arc<()>,bool);
    fn find(fd:u64)->Option<Found>{FILES.lock().unwrap().inet(fd as i32)}
    pub fn buffer(a:[u64;6],write:bool)->Option<Done>{Some(exchange(&find(a[0])?,a,write))}
    pub fn exchange(_:&Found,a:[u64;6],write:bool)->Done{say("inet",write,a[2],a[3])}
MESSAGE
}
mod packets{
    use super::*;
    pub type Socket=(Arc<()>,bool);
    pub fn find(fd:i32)->Option<Socket>{FILES.lock().unwrap().unix_packets(fd)}
    pub fn receive_buffer(_:&Socket,_:usize,len:usize,flags:u64)->Done{say("packets",false,len as u64,flags)}
    pub fn send_buffer(_:&Socket,_:usize,len:u64,flags:u64)->Done{say("packets",true,len,flags)}
    pub fn message(_:&Socket,_:usize,flags:u64,receiving:bool)->Done{say("packets message",!receiving,0,flags)}
}
fn pair_io(fd:i32,at:usize,len:u64,flags:u64,write:bool)->Option<Done>{
    let (stream,waits)={
        let files=FILES.lock().unwrap();
        let stream=files.unix_stream(fd).filter(|s|s.paired)?;
        (stream,files.fcntl(fd,3).ok()?&0o4000==0)
    };
    Some(pair_transfer(&stream,waits,at,len,flags,write))
}
fn pair_transfer(_:&Endpoint,waits:bool,_:usize,len:u64,flags:u64,write:bool)->Done{assert!(waits);say("pair",write,len,flags)}
"""
    routed = "enum Route" in lookup
    source = source.replace("MESSAGE", """
    pub fn message(_:&Found,a:[u64;6],receiving:bool)->Done{say("inet message",!receiving,0,a[2])}""" if routed else """
    pub fn message(a:[u64;6],receiving:bool)->Option<Done>{find(a[0])?;Some(say("inet message",!receiving,0,a[2]))}""")
    return (TABLE + source + (lookup + calls + message).replace("pub(super) ", "") + "\n    let _=stream;Ok(77)\n}\n" + r"""
fn counted(call:impl FnOnce()->Done)->(Done,Vec<String>,[usize;2]){
    LOOKUPS.store(0,Relaxed);FILES.1.store(0,Relaxed);
    let result=call();free();
    (result,taken(),[LOOKUPS.load(Relaxed),FILES.1.load(Relaxed)])
}
const RECV:usize=0;const SEND:usize=1;const RECVMSG:usize=2;const SENDMSG:usize=3;
fn call(which:usize,fd:u64,len:u64,flags:u64,name:u64)->(Done,Vec<String>,[usize;2]){
    counted(||match which{
        RECV=>receive_from([fd,8,len,flags,name,name]),
        SEND=>send_to([fd,8,len,flags,name,name]),
        _=>message([fd,8,flags,0,0,0],which==RECVMSG),
    })
}
fn main(){
""" + case + "\n}\n")


class SocketLookups(unittest.TestCase):
    def test_socket_contract(self):
        pilot(sockets(r"""
    for (which,fd,len,flags,name,result,events) in [
        (RECV,4,9,0,7,Ok(5),vec!["inet write=false 9 0x0"]),
        (RECV,5,9,2,0,Ok(5),vec!["packets write=false 9 0x2"]),
        (RECV,5,9,2,7,Err("endereço no recebimento de pacote Unix anônimo"),vec![]),
        (RECV,6,9,2,0,Ok(5),vec!["pair write=false 9 0x2"]),
        (RECV,6,9,2,7,Err("recvfrom fora do perfil de stream Unix concedida"),vec![]),
        (RECV,7,4,0x100,0,Ok(4),vec!["status"]),
        (RECV,7,9,2,0,Ok(3),vec!["adopted peek=true"]),
        (RECV,3,9,0,0,Ok(-88),vec![]),
        (RECV,99,9,0,0,Ok(-9),vec![]),
        (SEND,4,9,0,7,Ok(5),vec!["inet write=true 9 0x0"]),
        (SEND,5,9,0,0,Ok(5),vec!["packets write=true 9 0x0"]),
        (SEND,6,9,0,0,Ok(5),vec!["pair write=true 9 0x0"]),
        (SEND,7,9,0,0,Err("sendto fora do perfil de pacotes Unix"),vec![]),
        (SEND,3,9,0,0,Ok(-88),vec![]),
        (SEND,99,9,0,0,Ok(-9),vec![]),
        // The address is refused before the number is.
        (SEND,99,9,0,7,Err("endereço no envio de pacote Unix anônimo"),vec![]),
        (RECVMSG,4,0,2,0,Ok(5),vec!["inet message write=false 0 0x2"]),
        (SENDMSG,5,0,2,0,Ok(5),vec!["packets message write=true 0 0x2"]),
        (RECVMSG,6,0,0,0,Ok(77),vec![]),
        (RECVMSG,3,0,0,0,Ok(-88),vec![]),
        (RECVMSG,99,0,0,0,Ok(-9),vec![]),
    ] {
        let (got,log,_)=call(which,fd,len,flags,name);
        assert_eq!((got,log),(result.map_err(Pending),events.iter().map(|e|e.to_string()).collect()),
            "call={which} fd={fd} name={name}");
    }
"""))

    def test_socket_looks_once(self):
        pilot(sockets(r"""
    let mut costs=Vec::new();
    for which in [RECV,SEND,RECVMSG] {
        for fd in [4,5,6,7,3,99] { costs.push((which,fd,call(which,fd,9,0,0).2)); }
    }
    println!("call fd [lookups, FILES] {costs:?}");
    assert!(costs.iter().all(|(_,_,cost)|cost[1]==1),"{costs:?}");
"""))


# What poll, epoll and fstat ask about a number. The real `pollable` refuses
# every kind that has no native descriptor to wait on.
KINDS = r"""
use std::sync::atomic::{AtomicU8};
#[derive(Clone,Debug,PartialEq)]
enum PollDescriptor{Pipe(i32),Inet(i32)}
struct Unconnected{shutdown:AtomicU8}
struct Socket(i32);
impl Socket{
    fn host(&self)->Option<()>{(self.0==4).then_some(())}
    fn is_stream(&self)->bool{self.0==40}
}
// 4 has a destination, 40 is a stream and 41 a datagram socket without one.
fn look(fd:i32)->bool{assert!(FILES.held());LOOKUPS.fetch_add(1,Relaxed);fd!=99}
impl Descriptors{
    fn uevent(&self,fd:i32)->Option<&'static AtomicBool>{
        static BOUND:AtomicBool=AtomicBool::new(true);static OPEN:AtomicBool=AtomicBool::new(false);
        look(fd);match fd{20=>Some(&BOUND),21=>Some(&OPEN),_=>None}
    }
    fn unconnected_unix(&self,fd:i32)->Option<Unconnected>{
        look(fd);matches!(fd,30|31).then(||Unconnected{shutdown:AtomicU8::new((fd-30) as u8)})
    }
    fn inet(&self,fd:i32)->Option<(Arc<Socket>,bool)>{look(fd);matches!(fd,4|40|41).then(||(Arc::new(Socket(fd)),true))}
    fn is_file(&self,fd:i32)->bool{look(fd);fd==3}
    fn character_device(&self,fd:i32)->Option<Device>{look(fd);(fd==16).then_some(Device)}
    fn pollable(&self,fd:i32)->Result<Option<PollDescriptor>,Pending>{
        if !look(fd){return Ok(None)}
        match fd{8=>Ok(Some(PollDescriptor::Pipe(8))),4=>Ok(Some(PollDescriptor::Inet(4))),_=>Err(Pending("kind"))}
    }
    fn fcntl(&self,fd:i32,_:u32)->Result<i64,Pending>{Ok(if look(fd){0}else{-9})}
    fn proc_node(&self,fd:i32)->Option<Device>{look(fd);(fd==14).then_some(Device)}
    fn shared_memory(&self,fd:i32)->Option<Option<()>>{look(fd).then_some((fd==17).then_some(()))}
    fn resource(&self,fd:i32)->Option<&'static FileResource>{
        static PLAIN:FileResource=FileResource(false);static VOLUME:FileResource=FileResource(true);
        look(fd);match fd{3=>Some(&PLAIN),18=>Some(&VOLUME),_=>None}
    }
}
struct Device;
impl Device{fn metadata(&self)->[u8;128]{[1;128]}}
#[derive(Clone)]
struct FileResource(bool);
impl FileResource{fn in_volume(&self)->bool{self.0} fn volume_status(&self){}}
fn counted<R>(call:impl FnOnce()->R)->(R,Vec<String>,[usize;2]){
    LOOKUPS.store(0,Relaxed);FILES.1.store(0,Relaxed);
    let result=call();free();
    (result,taken(),[LOOKUPS.load(Relaxed),FILES.1.load(Relaxed)])
}
"""


def poll(case):
    source = (LINUX / "fd_events.rs").read_text()
    constants = source[source.index("const POLLIN:"):source.index("pub(super) fn pipe(")]
    request = production("fd_events.rs", "struct Request {", "/// The relative timeout of")
    wait = production("fd_events.rs", "fn wait(\n", "    let mut interests")
    return (TABLE + KINDS + constants + request + wait + r"""
    let _=(timeout,duration,native);
    Ok(Ok(requests.iter().map(|r|if r.descriptor.is_some(){0xaaaa}else{r.revents}).collect()))
}
fn one(fd:i32,events:u16)->(Result<u16,Pending>,Vec<String>,[usize;2]){
    counted(||wait([(fd,events)].into_iter(),0,None).map(|r|r.unwrap()[0]))
}
use std::time::Duration;
fn main(){
""" + case + "\n}\n")


def control(case):
    body = production("epoll.rs", "pub(super) fn control(", "pub(super) fn wait(").replace("pub(super) ", "")
    constants = production("epoll.rs", "const EVENT_SIZE", "struct Registration {")
    return (TABLE + KINDS + constants + r"""
const EBADF:i64=9;const EFAULT:i64=14;const EINVAL:i64=22;
mod copy{pub fn read(_:usize,out:&mut [u8])->bool{assert!(super::SPACE.held());out.fill(0);out[0]=1;true}}
struct Epoll;
impl Epoll{fn control(&self,op:u64,_:i32,target:&PollDescriptor,_:(u32,u64),_:&Descriptors)->Result<i64,Pending>{
    assert!(FILES.held());log(format!("{op} {target:?}"));Ok(0)}}
impl Descriptors{fn epoll(&self,fd:i32)->Option<Epoll>{look(fd);(fd==50).then_some(Epoll)}}
""" + body + r"""
fn ask(set:u64,op:u64,fd:u64)->(Result<i64,Pending>,Vec<String>,[usize;2]){counted(||control([set,op,fd,8,0,0]))}
fn main(){
""" + case + "\n}\n")


def stat(case):
    body = production("file_syscalls/metadata.rs", "pub(in super::super) fn fstat(", "/// Whether a descriptor is a file of")
    body = body.replace("pub(in super::super) ", "").replace("super::super::ashmem", "ashmem")
    return (TABLE + KINDS + r"""
const EBADF:i64=9;
mod ashmem{pub fn metadata()->[u8;128]{[2;128]}}
fn write_stat_bytes(bytes:&[u8;128],_:usize)->Result<i64,Pending>{free();log(format!("bytes {} {}",bytes[0],bytes[17]));Ok(0)}
fn write_stat(file:&FileResource,_:usize,fd:Option<i32>)->Result<i64,Pending>{free();log(format!("file {} {fd:?}",file.0));Ok(0)}
fn write_status(_:(),_:usize)->Result<i64,Pending>{free();log("volume");Ok(0)}
""" + body + r"""
fn main(){
""" + case + "\n}\n")


class DescriptorKinds(unittest.TestCase):
    def test_poll_contract(self):
        pilot(poll(r"""
    for (fd,events,result) in [
        (-1,1,Ok(0)),(3,0x145,Ok(0x145)),(3,0x2001,Ok(1)),(16,5,Ok(5)),(99,1,Ok(32)),(99,0x2001,Ok(32)),
        (8,5,Ok(0xaaaa)),(8,0x2001,Err("ppoll: máscara de eventos fora do perfil")),(4,0x2001,Ok(0xaaaa)),
        (20,1,Ok(0)),(20,5,Err("ppoll de uevent fora da assinatura")),(21,1,Err("ppoll de uevent fora da assinatura")),
        (30,5,Ok(4|16)),(30,1,Ok(16)),(31,0x2001,Ok(1|16|0x2000)),
        (40,5,Ok(4|16)),(41,5,Ok(4)),(41,1,Ok(0)),(77,1,Err("kind")),
    ] { assert_eq!(one(fd,events).0,result.map_err(Pending),"fd={fd} events={events:#x}"); }
"""))

    def test_poll_lookups(self):
        pilot(poll(r"""
    let costs:Vec<_>=[3,8,4,99].map(|fd|(fd,one(fd,1).2)).into();
    println!("fd [lookups, FILES] {costs:?}");
    assert!(costs.iter().all(|(_,cost)|cost[0]<=2&&cost[1]==1),"{costs:?}");
"""))

    def test_epoll_contract(self):
        pilot(control(r"""
    for (set,op,fd,result,events) in [
        (50,1,8,Ok(0),vec!["1 Pipe(8)"]),(50,3,4,Ok(0),vec!["3 Inet(4)"]),
        (50,1,3,Ok(-1),vec![]),(50,2,3,Ok(-1),vec![]),(50,1,16,Ok(-1),vec![]),
        (50,1,99,Ok(-9),vec![]),(50,2,99,Ok(-9),vec![]),
        (50,1,40,Ok(-1),vec![]),(50,2,40,Ok(-2),vec![]),
        (50,1,20,Err("kind"),vec![]),(50,2,30,Err("kind"),vec![]),
        (3,1,3,Ok(-22),vec![]),(3,1,8,Ok(-22),vec![]),(99,1,3,Ok(-9),vec![]),(50,4,8,Ok(-22),vec![]),
    ] {
        let (got,log,_)=ask(set,op,fd);
        assert_eq!((got,log),(result.map_err(Pending),events.iter().map(|e|e.to_string()).collect()),"set={set} op={op} fd={fd}");
    }
"""))

    def test_epoll_lookups(self):
        pilot(control(r"""
    let costs:Vec<_>=[(1,8),(2,8),(1,4)].map(|(op,fd)|ask(50,op,fd).2).into();
    println!("[lookups, FILES] {costs:?}");
    // The set and its target.
    assert!(costs.iter().all(|cost|*cost==[2,1]),"{costs:?}");
"""))

    def test_stat_contract(self):
        pilot(stat(r"""
    for (fd,result,events) in [
        (3,0,vec!["file false Some(3)"]),(18,0,vec!["volume"]),(16,0,vec!["bytes 1 1"]),(14,0,vec!["bytes 1 1"]),
        (17,0,vec!["bytes 2 2"]),(4,0,vec!["bytes 0 193"]),(8,-9,vec![]),(99,-9,vec![]),
    ] {
        let (got,log,_)=counted(||fstat(fd,8));
        assert_eq!((got,log),(Ok(result),events.iter().map(|e|e.to_string()).collect()),"fd={fd}");
    }
"""))

    def test_stat_lookups(self):
        pilot(stat(r"""
    let costs:Vec<_>=[3,18].map(|fd|counted(||fstat(fd,8)).2).into();
    println!("[lookups, FILES] {costs:?}");
    assert!(costs.iter().all(|cost|*cost==[1,1]),"{costs:?}");
"""))


def parts(case):
    """The vector calls and the choice of the sink in `write`."""
    vector = production("streams.rs", "/// `readv` and `preadv`.", "/// The supervisor's inherited stream")
    sink = production("streams.rs", "pub(super) fn write(", "    let space = SPACE")
    body = (vector + sink).replace("pub(super) ", "").replace("super::", "")
    return TABLE + r"""
const EBADF:i64=9;const EINVAL:i64=22;const MAX_IOVECS:u64=1024;
mod errno{pub const EBADF:i64=9;}
mod descriptors{#[derive(PartialEq)] pub enum CharacterDevice{Null}}
struct Stream(Kind);
impl Stream{fn is_property_service(&self)->bool{self.0==Adopted}}
impl Descriptors{
    fn is_stream(&self,fd:i32)->bool{kind(fd).is_some()&&fd==0}
    fn is_file(&self,fd:i32)->bool{matches!(kind(fd),Some(File|Path))}
    fn readable(&self,fd:i32)->bool{kind(fd).is_some_and(|k|k!=Path)}
    fn resolve_io(&self,fd:i32)->Option<()>{(kind(fd)==Some(File)).then_some(())}
    fn pipe_end(&self,fd:i32)->Option<()>{matches!(kind(fd),Some(PipeRead|PipeWrite)).then_some(())}
    fn inet(&self,fd:i32)->Option<()>{(kind(fd)==Some(Inet)).then_some(())}
    fn unix_stream(&self,fd:i32)->Option<Stream>{let k=kind(fd)?;matches!(k,Paired|Adopted).then_some(Stream(k))}
    // 13 stands for a datagram socket connected to logd.
    fn log_socket(&self,fd:i32)->Option<()>{(kind(fd)==Some(Ready)).then_some(())}
    fn character_device(&self,fd:i32)->Option<descriptors::CharacterDevice>{
        (kind(fd)==Some(Null)).then_some(descriptors::CharacterDevice::Null)
    }
    // 8 is only readable.
    fn fcntl(&self,fd:i32,_:u32)->Result<i64,Pending>{Ok(match kind(fd){None=>-9,Some(PipeRead)=>0,_=>1})}
}
// Two parts of eight bytes, or as many as the count says.
fn vectors(_:usize,count:u64)->Result<Result<Vec<(usize,u64)>,i64>,Pending>{
    Ok(if count==1023{Err(-14)}else{Ok((0..count).map(|i|(8*(i as usize+1),8)).collect())})
}
mod file_syscalls{pub fn read(a:[u64;6],_:bool)->Result<i64,super::Pending>{super::free();super::log(format!("read {} {}",a[1],a[2]));Ok(a[2] as i64)}}
mod dispatch{pub fn write_one(_:i32,at:usize,len:u64)->Result<i64,super::Pending>{super::free();super::log(format!("write {at} {len}"));Ok(len as i64)}}
""" + body + r"""
    let _=(address,stream);
    log(match (stream.is_some(),property.is_some(),log_is(&log)){(true,false,false)=>"stream",(false,true,false)=>"property",(false,false,true)=>"log",_=>"mixed"});
    Ok(1)
}
fn log_is(log:&Option<()>)->bool{log.is_some()}
fn counted<R>(call:impl FnOnce()->R)->(R,Vec<String>,[usize;2]){
    LOOKUPS.store(0,Relaxed);FILES.1.store(0,Relaxed);
    let result=call();free();
    (result,taken(),[LOOKUPS.load(Relaxed),FILES.1.load(Relaxed)])
}
fn main(){
""".replace("    log(match", "    crate::log(match") + case + "\n}\n"


class VectorLookups(unittest.TestCase):
    def test_parts_contract(self):
        pilot(parts(r"""
    let both=|verb:&str|vec![format!("{verb} 8 8"),format!("{verb} 16 8")];
    for (fd,count,result,events) in [
        (0,2,Ok(16),both("read")),(3,2,Ok(16),both("read")),(8,2,Ok(8),vec!["read 8 8".into()]),
        (4,2,Ok(8),vec!["read 8 8".into()]),(5,1,Ok(8),vec!["read 8 8".into()]),
        (5,2,Err("readv de descritor sem fluxo de bytes"),vec![]),(15,2,Ok(-9),vec![]),(99,2,Ok(-9),vec![]),
        (3,0,Ok(0),vec!["read 0 0".into()]),(99,1023,Ok(-14),vec![]),
    ] {
        let (got,log,_)=counted(||read_parts([fd,8,count,0,0,0],false));
        assert_eq!((got,log),(result.map_err(Pending),events),"readv fd={fd} count={count}");
    }
    for (fd,result,events) in [
        (0,None,vec![]),(3,Some(Ok(16)),both("write")),(9,Some(Ok(16)),both("write")),(4,Some(Ok(16)),both("write")),
        (15,None,vec![]),(5,None,vec![]),(99,None,vec![]),
    ] {
        let (got,log,_)=counted(||write_parts([fd,8,2,0,0,0]));
        assert_eq!((got,log),(result,events),"writev fd={fd}");
    }
"""))

    def test_sink_contract(self):
        pilot(parts(r"""
    for (fd,vectored,result,event) in [
        (0,false,Ok(1),"stream"),(7,false,Ok(1),"property"),(13,true,Ok(1),"log"),
        (16,false,Ok(2),""),(16,true,Ok(16),""),(3,false,Ok(-9),""),(6,false,Ok(-9),""),
        (8,false,Ok(-9),""),(99,false,Ok(-9),""),
    ] {
        let (got,log,_)=counted(||write([fd,8,2,0,0,0],vectored));
        assert_eq!((got,log.concat().as_str()),(result,event),"write fd={fd}");
    }
"""))

    def test_vector_lookups(self):
        pilot(parts(r"""
    let read=counted(||read_parts([3,8,2,0,0,0],false)).2;
    let written=counted(||write_parts([3,8,2,0,0,0])).2;
    let sink=counted(||write([0,8,2,0,0,0],false)).2;
    println!("[lookups, FILES] read={read:?} written={written:?} sink={sink:?}");
    assert_eq!((read,written,sink),([2,1],[2,1],[3,1]));
"""))


class BinderEntry(unittest.TestCase):
    def test_header_guard(self):
        source = (LINUX / "binder/mod.rs").read_text()
        entry = source[source.index("fn write_read("):source.index("    let size = u64_field(&header, 0);")]
        pilot(r"""
use std::sync::{Mutex,MutexGuard,LockResult,atomic::{AtomicUsize,Ordering::Relaxed}};
const EFAULT:i64=14;
#[derive(Debug,PartialEq)] struct Pending(&'static str);
struct OpenFile;struct Domain;
static LOCKS:AtomicUsize=AtomicUsize::new(0);
static STEPS:Mutex<Vec<&'static str>>=Mutex::new(Vec::new());
static MODE:AtomicUsize=AtomicUsize::new(0);
struct Space;struct Lock(Mutex<Space>);
static SPACE:Lock=Lock(Mutex::new(Space));
impl Lock{fn lock(&self)->LockResult<MutexGuard<'_,Space>>{LOCKS.fetch_add(1,Relaxed);self.0.lock()}}
impl Space{fn accessible(&self,_:usize,len:usize,write:bool)->Result<bool,Pending>{
    assert_eq!(len,48);STEPS.lock().unwrap().push(if write{"write?"}else{"read?"});
    match (MODE.load(Relaxed),write){(1,false)|(3,true)=>Ok(false),(4,true)=>Err(Pending("host")),_=>Ok(true)}
}}
mod copy{pub fn read(_:usize,out:&mut [u8])->bool{
    assert!(super::SPACE.0.try_lock().is_err());super::STEPS.lock().unwrap().push("read");
    out[0]=9;super::MODE.load(super::Relaxed)!=2}}
fn read_bytes(at:usize,bytes:&mut [u8])->Result<bool,Pending>{
    let space=SPACE.lock().unwrap_or_else(|e|e.into_inner());
    Ok(space.accessible(at,bytes.len(),false)?&&copy::read(at,bytes))
}
""" + entry + r"""
    let _=(binder,domain);
    Ok(i64::from(header[0]))
}
fn main(){
    let mut locks=0;
    for (mode,result,steps) in [(0,Ok(9),vec!["read?","read","write?"]),(1,Ok(-14),vec!["read?"]),
        (2,Ok(-14),vec!["read?","read"]),(3,Ok(-14),vec!["read?","read","write?"]),
        (4,Err(Pending("host")),vec!["read?","read","write?"])] {
        MODE.store(mode,Relaxed);LOCKS.store(0,Relaxed);
        assert_eq!(write_read(8,&Mutex::new(OpenFile),None),result);
        assert_eq!(std::mem::take(&mut *STEPS.lock().unwrap()),steps);
        assert!(SPACE.0.try_lock().is_ok());
        locks=locks.max(LOCKS.load(Relaxed));
    }
    println!("locks={locks}");
    assert_eq!(locks,1);
}
""")

    def test_plain_parcel_skips_table(self):
        # The submission fixture of the Binder cases, with a counted table.
        from . import binder_submission as binder
        original = binder.SUBMISSION
        binder.SUBMISSION = LINUX / "binder/submission.rs"
        try:
            source = binder.fixture()
        finally:
            binder.SUBMISSION = original
        table = "static FILES:Mutex<Files>=Mutex::new(Files(None));"
        self.assertEqual(source.count(table), 1)
        pilot(source.replace(table, r"""
struct Counted(Mutex<Files>,std::sync::atomic::AtomicUsize);
static FILES:Counted=Counted(Mutex::new(Files(None)),std::sync::atomic::AtomicUsize::new(0));
impl Counted{
    fn lock(&self)->std::sync::LockResult<std::sync::MutexGuard<'_,Files>>{
        self.1.fetch_add(1,std::sync::atomic::Ordering::Relaxed);self.0.lock()
    }
    fn try_lock(&self)->std::sync::TryLockResult<std::sync::MutexGuard<'_,Files>>{self.0.try_lock()}
}
""") + r"""
fn main(){
    let d=Domain::default();
    load(CLEAR_BUF,b"message",&[]);
    assert_eq!(submit_parcel(&d,0,false),Ok(Ok(Submission::Complete)));
    let plain=FILES.1.swap(0,std::sync::atomic::Ordering::Relaxed);
    let mut bytes=vec![0;OBJECT_SIZE];
    bytes[..4].copy_from_slice(&TYPE_BINDER.to_le_bytes());
    load(0,&bytes,&[0]);
    assert_eq!(submit_parcel(&d,0,false),Ok(Ok(Submission::Complete)));
    let object=FILES.1.load(std::sync::atomic::Ordering::Relaxed);
    println!("plain={plain} object={object}");
    assert_eq!((plain,object),(0,1));
}
""")


FUTEX = r"""
use std::{collections::VecDeque,sync::{Arc,Condvar,LockResult,Mutex,MutexGuard,
    atomic::{AtomicUsize,Ordering}},time::{Duration,Instant}};
use Ordering::Relaxed;
const EFAULT:i64=14;
#[derive(Debug,PartialEq)] struct Pending(&'static str);
mod wait_address{pub enum WaitError{TimedOut,Interrupted,Fault,OutOfMemory,Unsupported}
    pub unsafe fn wait_shared(_:usize,_:u32,_:Option<super::Duration>)->Result<(),WaitError>{unreachable!()}}
use wait_address::WaitError;
mod process{pub enum Clock{Monotonic,Realtime} pub fn clock_time(_:Clock)->Result<(u32,u32),()>{Ok((0,0))}}
mod copy{pub fn read(_:usize,out:&mut [u8])->bool{out.fill(0);true}}
struct AddressSpace;
static LOCKS:AtomicUsize=AtomicUsize::new(0);
struct Lock(Mutex<AddressSpace>);static SPACE:Lock=Lock(Mutex::new(AddressSpace));
impl Lock{fn lock(&self)->LockResult<MutexGuard<'_,AddressSpace>>{LOCKS.fetch_add(1,Relaxed);self.0.lock()}}
// 8 is a private word, 16 a word of a shared file and 32 is not mapped.
impl AddressSpace{
    fn accessible(&self,at:usize,_:usize,_:bool)->Result<bool,Pending>{Ok(at!=32)}
    fn atomic_word(&self,_:usize,_:bool)->Result<bool,Pending>{Ok(false)}
    fn private_file_word(&self,at:usize)->Result<bool,Pending>{Ok(at!=32)}
    fn shared_file_word(&self,at:usize)->bool{at==16}
    fn pin_shared_wait(_:MutexGuard<'static,Self>,_:usize){unreachable!()}
}
struct AtomicU32;impl AtomicU32{unsafe fn from_ptr(_:*mut u32)->&'static Self{unreachable!()}
    fn load(&self,_:Ordering)->u32{unreachable!()}}
"""


class FutexWake(unittest.TestCase):
    def source(self):
        text = (LINUX / "threads/futex.rs").read_text()
        text = text[text.index("static WAITERS:"):].split("#[cfg(test)]")[0]
        return FUTEX + text.replace("pub(in crate::subsystems::linux) ", "").replace("pub(super) ", "")

    def test_wake_contract(self):
        pilot(self.source() + r"""
fn main(){
    let call=|at,op,value|futex([at,op,value,0,0,0]);
    let positive=Err(Pending("futex wake exige contagem positiva neste perfil"));
    for op in [1,129]{
        assert_eq!(call(8,op,1),Ok(0));
        assert_eq!(call(10,op,1),Ok(-22));
        assert_eq!(call(10,op,0),Ok(-22));
        assert_eq!(call(8,op,0),positive);
        assert_eq!(call(8,op,u32::MAX as u64),positive);
        assert_eq!(call(32,op,0),positive);
    }
    assert_eq!((call(32,1,1),call(32,129,1)),(Ok(-14),Ok(0)));
    assert_eq!(call(16,1,1),Err(Pending("futex wake compartilhado sem publicador por sessão")));
    assert_eq!(call(16,129,1),Ok(0));
    assert_eq!((call(8,128,7),call(32,128,0),call(10,128,0)),(Ok(-11),Ok(-14),Ok(-22)));
    // A wait of a word that still holds its value is found by a private wake.
    for op in [0,128]{
        let waiter=std::thread::spawn(move||futex([8,op,0,0,0,0]));
        while futex([8,129,1,0,0,0])==Ok(0){std::thread::yield_now();}
        assert_eq!(waiter.join().unwrap(),Ok(0));
    }
    assert!(WAITERS.lock().unwrap().is_empty());
}
""")

    def test_private_wake_leaves_space(self):
        pilot(self.source() + r"""
fn main(){
    let mut seen=[0;2];
    for (at,op) in [1,129].into_iter().enumerate(){
        LOCKS.store(0,Relaxed);
        assert_eq!(futex([8,op,1,0,0,0]),Ok(0));
        seen[at]=LOCKS.load(Relaxed);
    }
    println!("shared={} private={}",seen[0],seen[1]);
    assert_eq!(seen,[1,0]);
}
""")


class MappingWindow(unittest.TestCase):
    def test_window(self):
        from .mapping_calls import fixture
        code = fixture("overlapping").replace("|m| m.range.start < range.end",
                                              "|m| {visit(); m.range.start < range.end}")
        pilot(code + r"""
fn main(){
    let mut s=AddressSpace::default();
    s.owned=[1..4,4..6,9..12].into_iter().map(|r|row(r,Backing::Plain)).collect();
    for a in 0..14{for b in a+1..=14{
        let expected:Vec<_>=s.owned.iter().filter(|m|m.range.start<b&&m.range.end>a).map(|m|m.range.clone()).collect();
        assert_eq!(s.overlapping(&(a..b)).iter().map(|m|m.range.clone()).collect::<Vec<_>>(),expected);
    }}
    s.owned=(0..4096).map(|i|row(i..i+1,Backing::Plain)).collect();
    reset();assert_eq!(s.overlapping(&(4000..4001)).len(),1);
    let visits=VISITS.load(Relaxed);println!("visits={visits}");
    assert!((1..=26).contains(&visits));
}
""")
        # The three calls that act on one range take that window.
        for name, method, uses in (("map", "munmap", 1), ("map", "mremap", 1), ("advice", "madvise", 2),
                                   ("advice", "name", 1),
                                   ("protection", "mprotect", 1)):
            source = (LINUX / f"memory/syscalls/{name}.rs").read_text()
            body = re.search(rf"^    pub\(in [a-z:]+\) fn {method}\(.*?^    }}", source, re.M | re.S)[0]
            self.assertEqual(len(re.findall(r"\.overlapping\(", body)), uses, method)
            self.assertNotRegex(body, r"self\s*\.owned\s*\.iter\(", method)


class RangeName(unittest.TestCase):
    def source(self):
        text = (LINUX / "memory/syscalls/advice.rs").read_text()
        body = text[text.index("        let mut name = Vec::new();"):text.index("        let named_image;")]
        return r"""
use std::cell::{Cell,RefCell};
const PAGE_SIZE:usize=16384;const EFAULT:i64=14;const EINVAL:i64=22;
#[derive(Debug,PartialEq)] struct Pending(&'static str);
thread_local!{static TEXT:RefCell<(usize,Vec<u8>)>=RefCell::default();static ASKED:Cell<usize>=Cell::new(0);
    // The page from which the answer is a refusal, and whether the host fails there.
    static LIMIT:Cell<(usize,bool)>=Cell::new((0,false));}
struct AddressSpace;
impl AddressSpace{fn accessible(&self,at:usize,len:usize,write:bool)->Result<bool,Pending>{
    assert!(!write&&len>0);ASKED.set(ASKED.get()+1);
    let Some(end)=at.checked_add(len) else{return Ok(false)};let (limit,fails)=LIMIT.get();
    if end<=limit{Ok(true)}else if fails{Err(Pending("host"))}else{Ok(false)}}}
mod platforms{pub mod memory{pub mod copy{pub fn read(at:usize,out:&mut [u8])->bool{
    crate::TEXT.with_borrow(|(start,text)|for (i,b) in out.iter_mut().enumerate(){
        *b=text.get(at+i-start).copied().unwrap_or(b'~')});true}}}}
fn read_name(address:u64)->Result<i64,Pending>{
    AddressSpace.name(address).map(|r|r.map_or_else(|e|e,|name|{
        TEXT.with_borrow(|(_,text)|assert_eq!(name,text[..name.len()]));name.len() as i64}))
}
impl AddressSpace{fn name(&self,address:u64)->Result<Result<Vec<u8>,i64>,Pending>{
""" + re.sub(r"return Ok\((-E\w+)\)", r"return Ok(Err(\1))", body) + r"""
    Ok(Ok(name))
}}
fn ask(at:usize,text:&[u8],limit:usize,fails:bool)->(Result<i64,Pending>,usize){
    TEXT.set((at,text.to_vec()));LIMIT.set((limit,fails));ASKED.set(0);
    (read_name(at as u64),ASKED.get())
}
"""

    def test_name_contract(self):
        pilot(self.source() + r"""
fn main(){
    let (p,all)=(PAGE_SIZE,usize::MAX);
    let is=|at,text:&[u8],limit,expected|assert_eq!(ask(at,text,limit,false).0,Ok(expected),"{at} {text:?}");
    is(p,b"scudo:primary\0",all,13);
    is(p,b"\0",all,0);
    is(p,&[&[b'a';79][..],b"\0"].concat(),all,79);
    is(p,&[b'a';80],all,-22);
    for bad in [31,127,255,b'\\',b'`',b'$',b'[',b']']{is(p,&[b'a',bad,0],all,-22);}
    // Bytes after the end do not count, and a name may end at the last one.
    is(p,b"ab\0\xff",all,2);
    is(2*p-3,b"ab\0",2*p,2);
    is(2*p-3,b"abcd\0",all,4);
    // The first problem in order answers: bad byte, then the missing page.
    is(2*p-3,b"abc",2*p,-14);
    is(2*p-3,b"a$c",2*p,-22);
    is(p,b"a\0",p,-14);
    is(usize::MAX-2,b"abc",all,-14);
    assert_eq!(ask(2*p-3,b"abc",2*p,true).0,Err(Pending("host")));
    assert_eq!(ask(2*p-3,b"a$c",2*p,true).0,Ok(-22));
    assert_eq!(ask(2*p-3,b"ab\0",2*p,true).0,Ok(2));
}
""")

    def test_name_asks_by_page(self):
        pilot(self.source() + r"""
fn main(){
    let p=PAGE_SIZE;let long=[&[b'a';79][..],b"\0"].concat();
    let counts=[ask(p,b"scudo:primary\0",usize::MAX,false).1,ask(p,&long,usize::MAX,false).1,
        ask(2*p-3,&long,usize::MAX,false).1];
    println!("counts={counts:?}");
    assert_eq!(counts,[1,1,2]);
}
""")
