"""One hold of the descriptor table per socket call. Real calls, fake table and transports."""
import unittest

from .selecao import pilot
from .syscall_lookups import LINUX, TABLE, production, route


def functions(name, *names):
    import re
    source = (LINUX / name).read_text()
    found = []
    for each in names:
        match = re.search(r"^(?:pub(?:\([^)]*\))? )?fn " + each + r"\b.*?^}", source, re.M | re.S)
        assert match, each
        found.append(match.group())
    return "\n".join(found)


def calls(case):
    old = "fn endpoint(" in (LINUX / "sockets/mod.rs").read_text()
    lookup = production("sockets/mod.rs", "fn endpoint(", "/// What a call") if old else ""
    lookup += route()
    options = functions("sockets/options.rs", "get_option", "set_option")
    default = next(line for line in (LINUX / "sockets/mod.rs").read_text().splitlines()
                   if line.startswith("const DEFAULT_SOCKET_BUFFER:"))
    options = default + "\n" + options
    ends = functions("sockets/endpoints.rs", "bind", "connect", "shutdown", "accept", "get_peer_name", "get_own_name", "listen")
    listen = functions("sockets/inet/mod.rs", "listen")
    # Both shapes of the IP side reach the same double.
    inet = r"""
    pub fn get_option(a:[u64;6])->Option<Done>{find(a[0])?;Some(say("inet get"))}
    pub fn set_option(a:[u64;6])->Option<Done>{find(a[0])?;Some(say("inet set"))}
    pub fn bind(a:[u64;6])->Option<Done>{find(a[0])?;Some(say("inet bind"))}
    pub fn connect(a:[u64;6])->Option<Done>{find(a[0])?;network()?;Some(say("inet connect"))}
    pub fn accept(a:[u64;6])->Option<Done>{find(a[0])?;Some(say("inet accept"))}
    pub fn shutdown(a:[u64;6])->Option<Done>{find(a[0])?;Some(say("inet shutdown"))}
    pub fn name(a:[u64;6],peer:bool)->Option<Done>{find(a[0])?;Some(say(if peer{"inet peer"}else{"inet own"}))}
""" if old else r"""
    pub fn get_option(_:&Socket,_:[u64;6])->Done{say("inet get")}
    pub fn set_option(_:&Socket,_:[u64;6])->Done{say("inet set")}
    pub fn bind(_:&Socket,_:[u64;6])->Done{say("inet bind")}
    pub fn connect(_:&Found,_:&&(),_:[u64;6])->Done{say("inet connect")}
    pub fn accept(_:&Found,_:[u64;6])->Done{say("inet accept")}
    pub fn shutdown(_:&Socket,_:u64)->i64{say("inet shutdown").unwrap()}
    pub fn name(_:&Socket,_:[u64;6],peer:bool)->Done{say(if peer{"inet peer"}else{"inet own"})}
"""
    text = "\n".join([lookup, options, ends]).replace("pub(in crate::subsystems::linux) ", "").replace("pub(super) ", "")
    return TABLE.replace("pub static FILES:Lock<Descriptors>=Lock::new(Descriptors);", "") \
        .replace("pub struct Descriptors;", "") + r"""
use std::{io,net::Shutdown,sync::atomic::AtomicU8};
const EBADF:i64=9;const EACCES:i64=13;const EFAULT:i64=14;const EINVAL:i64=22;const ENOTSOCK:i64=88;const AF_UNIX:u64=1;
const SOL_SOCKET:u64=1;const SO_TYPE:u64=3;const SO_ERROR:u64=4;const SO_SNDBUF:u64=7;const SO_RCVBUF:u64=8;
const SO_LINGER:u64=13;const SO_DOMAIN:u64=39;const SOCK_STREAM:u64=1;const SOCK_NONBLOCK:u64=0o4000;const SOCK_CLOEXEC:u64=0o2000000;
const MAX_PAYLOAD:usize=1<<20;
type Done=Result<i64,Pending>;
pub static FILES:Lock<Descriptors>=Lock::new(Descriptors{network:Some(&())});
pub struct Descriptors{network:Option<&'static ()>}
static APP:AtomicBool=AtomicBool::new(true);
static MEMORY:Mutex<[u8;64]>=Mutex::new([0;64]);
fn say(who:&str)->Done{free();log(who);Ok(5)}
// 20 is the uevent socket, 30 waits for a connection and 50 listens.
pub struct Wire;
impl Wire{
    fn has_unnamed_peer(&self)->io::Result<bool>{free();Ok(true)}
    fn shutdown(&self,_:Shutdown)->io::Result<()>{say("stream shutdown").unwrap();Ok(())}
}
pub struct Endpoint{paired:bool,connected:Wire}
impl Endpoint{fn new(_:(),_:Vec<()>)->Result<Self,()>{Ok(Self{paired:false,connected:Wire})}}
pub struct PacketStream;
static OBSERVE_SET:AtomicBool=AtomicBool::new(false);
static CAPACITIES:Mutex<Vec<(bool,i32)>>=Mutex::new(Vec::new());
impl PacketStream{
    fn shutdown(&self,_:Shutdown)->io::Result<()>{say("packets shutdown").unwrap();Ok(())}
    fn buffer(&self,send:bool)->Option<i32>{
        CAPACITIES.lock().unwrap().iter().rev().find(|v|v.0==send).map(|v|v.1)
    }
    fn set_buffer(&self,send:bool,capacity:std::num::NonZeroI32)->io::Result<()>{
        free();
        assert!(OBSERVE_SET.load(Relaxed));
        CAPACITIES.lock().unwrap().push((send,capacity.get()));
        Ok(())
    }
}
pub struct Unconnected{kind:u64,shutdown:AtomicU8}
pub struct Listener;
impl Listener{fn accept(&self)->io::Result<()>{say("accept").unwrap();Ok(())}}
static WAITING:Unconnected=Unconnected{kind:1,shutdown:AtomicU8::new(0)};
fn has(fd:i32,own:i32)->bool{assert!(FILES.held());LOOKUPS.fetch_add(1,Relaxed);fd==own}
impl Descriptors{
    fn guest_uid(&self)->u32{10009}
    fn inet(&self,fd:i32)->Option<inet::Found>{has(fd,4).then(||(Arc::new(inet::Socket),true))}
    fn unix_packets(&self,fd:i32)->Option<packets::Socket>{has(fd,5).then(||(Arc::new(PacketStream),true))}
    fn unix_stream(&self,fd:i32)->Option<Arc<Endpoint>>{has(fd,6).then(||Arc::new(Endpoint{paired:true,connected:Wire}))}
    fn uevent(&self,fd:i32)->Option<&'static Arc<AtomicBool>>{
        static BOUND:std::sync::LazyLock<Arc<AtomicBool>>=std::sync::LazyLock::new(||Arc::new(AtomicBool::new(false)));
        has(fd,20).then(||&*BOUND)
    }
    fn unconnected_unix(&self,fd:i32)->Option<&'static Unconnected>{has(fd,30).then_some(&WAITING)}
    fn unix_listener(&self,fd:i32)->Option<Arc<Listener>>{has(fd,50).then(||Arc::new(Listener))}
    fn fcntl(&self,fd:i32,_:u32)->Done{has(fd,0);Ok(if fd==99{-9}else{0})}
    fn publish_unix_stream(&mut self,_:Endpoint)->Option<i32>{Some(9)}
    fn excludes_private_name(&self,_:&[u8])->bool{true}
    fn has_app_volume(&self)->bool{false}
    fn unix_connect_token(&self,_:i32)->Result<(),i64>{unreachable!()}
    fn become_server(&mut self,_:i32,_:&(),_:inet::Socket)->i64{unreachable!()}
}
impl std::os::fd::AsFd for Endpoint{fn as_fd(&self)->std::os::fd::BorrowedFd<'_>{unreachable!()}}
fn app_network_of(_:&Descriptors)->Option<bool>{APP.load(Relaxed).then_some(true)}
fn app_network()->Option<bool>{app_network_of(&FILES.lock().unwrap())}
fn transport_error(_:io::Error)->Done{unreachable!()}
fn pair_transfer(_:&Endpoint,_:bool,_:usize,_:u64,_:u64,_:bool)->Done{unreachable!()}
fn read_guest(_:&AddressSpace,at:usize,out:&mut [u8])->Result<bool,Pending>{
    assert!(SPACE.held());
    if at+out.len()>64{return Ok(false)}
    out.copy_from_slice(&MEMORY.lock().unwrap()[at..at+out.len()]);
    if OBSERVE_SET.load(Relaxed){
        let size=i32::from_le_bytes(out.try_into().unwrap());
        log(format!("size {size}"));
    }
    Ok(true)
}
fn write_guest(_:&AddressSpace,at:usize,data:&[u8])->Result<bool,Pending>{
    assert!(SPACE.held());
    if at+data.len()>64{return Ok(false)}
    MEMORY.lock().unwrap()[at..at+data.len()].copy_from_slice(data);Ok(true)
}
fn bind_uevent(_:&AtomicBool,_:[u8;12])->i64{say("uevent").unwrap()}
fn with_unix_name(_:u64,_:u64,call:impl FnOnce(&[u8])->Done)->Done{free();call(b"/name")}
fn connect_log(_:i32,_:&[u8])->Option<Done>{None}
fn connect_endpoint(_:i32,_:&[u8])->Done{say("unix connect")}
mod process{pub fn pid()->i32{456}}
mod packets{
    use super::*;
    pub const SOCK_SEQPACKET:u64=5;
    pub type Socket=(Arc<PacketStream>,bool);
    pub fn find(fd:i32)->Option<Socket>{FILES.lock().unwrap().unix_packets(fd)}
    pub fn receive_buffer(_:&Socket,_:usize,_:usize,_:u64)->Done{unreachable!()}
}
mod errno{pub const EBADF:i64=9;}
mod inet{
    use super::*;
    const EOPNOTSUPP:i64=95;
    pub struct Socket;
    impl Socket{
        fn listen(&self,_:i32)->i64{say("inet listen").unwrap()}
        pub fn named(_:Vec<u8>)->Result<Self,i64>{unreachable!()}
    }
    pub type Found=(Arc<Socket>,bool);
    fn find(fd:u64)->Option<Found>{FILES.lock().unwrap().inet(fd as i32)}
    fn network()->Option<&'static ()>{FILES.lock().unwrap().network.clone()}
    pub fn exchange(_:&Found,_:[u64;6],_:bool)->Done{unreachable!()}
    pub fn write_sized(_:u64,_:u64,value:&[u8])->Done{say(&format!("sized {value:?}"))}
""" + inet + listen + "\n}\n" + text + r"""
const CALLS:[(&str,fn([u64;6])->Done);9]=[("get",get_option),("set",set_option),("bind",bind),("connect",connect),
    ("shutdown",shutdown),("accept",accept),("peer",get_peer_name),("own",get_own_name),("listen",listen)];
fn call(name:&str,args:[u64;6])->(Done,Vec<String>,usize){
    FILES.1.store(0,Relaxed);
    OBSERVE_SET.store(name=="set",Relaxed);
    let result=CALLS.iter().find(|c|c.0==name).unwrap().1(args);
    OBSERVE_SET.store(false,Relaxed);
    free();(result,taken(),FILES.1.load(Relaxed))
}
fn main(){
    {let mut m=MEMORY.lock().unwrap();m[8..12].copy_from_slice(&64i32.to_le_bytes());}
""" + case + "\n}\n"


CASES = r"""
    let named=SOCK_CLOEXEC|SOCK_NONBLOCK;
    // call, arguments: result, and what it reached.
    let table:Vec<(&str,[u64;6],Done,Vec<&str>)>=vec![
        ("get",[4,1,3,16,8,0],Ok(5),vec!["inet get"]),
        ("get",[5,1,3,16,8,0],Ok(0),vec![]),
        ("get",[6,1,3,16,8,0],Ok(0),vec![]),
        ("get",[6,1,7,16,8,0],Ok(-92),vec![]),
        ("get",[6,1,17,16,8,0],Ok(5),vec!["sized [200, 1, 0, 0, 25, 39, 0, 0, 25, 39, 0, 0]"]),
        ("get",[5,1,17,16,8,0],Ok(-92),vec![]),
        ("get",[99,1,17,16,8,0],Ok(-92),vec![]),
        ("get",[99,1,3,16,8,0],Ok(-9),vec![]),
        ("get",[3,1,7,16,8,0],Ok(-88),vec![]),
        ("get",[30,1,3,16,8,0],Ok(-88),vec![]),
        ("set",[4,1,33,8,4,0],Ok(5),vec!["inet set"]),
        ("set",[20,1,33,8,4,0],Ok(-1),vec![]),
        ("set",[20,1,8,8,4,0],Ok(-88),vec![]),
        ("set",[5,1,7,8,4,0],Ok(0),vec!["size 64"]),
        ("set",[5,1,7,8,3,0],Ok(-22),vec![]),
        ("set",[5,1,7,63,4,0],Ok(-14),vec![]),
        ("set",[5,1,33,8,4,0],Ok(-92),vec![]),
        ("set",[6,1,7,8,4,0],Ok(-92),vec![]),
        ("set",[99,1,7,8,4,0],Ok(-9),vec![]),
        ("bind",[4,8,12,0,0,0],Ok(5),vec!["inet bind"]),
        ("bind",[20,8,11,0,0,0],Ok(-22),vec![]),
        ("bind",[20,60,12,0,0,0],Ok(-14),vec![]),
        ("bind",[20,8,12,0,0,0],Ok(5),vec!["uevent"]),
        ("bind",[30,8,12,0,0,0],Ok(-13),vec![]),
        ("bind",[6,8,12,0,0,0],Ok(-22),vec![]),
        ("bind",[5,8,12,0,0,0],Ok(-88),vec![]),
        ("bind",[99,8,12,0,0,0],Ok(-9),vec![]),
        ("connect",[4,8,12,0,0,0],Ok(5),vec!["inet connect"]),
        ("connect",[30,8,12,0,0,0],Ok(5),vec!["unix connect"]),
        ("connect",[6,8,12,0,0,0],Ok(-106),vec![]),
        ("connect",[5,8,12,0,0,0],Ok(-88),vec![]),
        ("connect",[99,8,12,0,0,0],Ok(-9),vec![]),
        ("shutdown",[4,9,0,0,0,0],Ok(5),vec!["inet shutdown"]),
        ("shutdown",[5,1,0,0,0,0],Ok(0),vec!["packets shutdown"]),
        ("shutdown",[5,3,0,0,0,0],Ok(-22),vec![]),
        ("shutdown",[6,2,0,0,0,0],Ok(0),vec!["stream shutdown"]),
        ("shutdown",[6,3,0,0,0,0],Ok(-22),vec![]),
        ("shutdown",[30,3,0,0,0,0],Ok(-22),vec![]),
        ("shutdown",[30,1,0,0,0,0],Ok(0),vec![]),
        ("shutdown",[50,1,0,0,0,0],Err(Pending("shutdown de socket fora do perfil de stream")),vec![]),
        ("shutdown",[3,1,0,0,0,0],Ok(-88),vec![]),
        ("shutdown",[99,1,0,0,0,0],Ok(-9),vec![]),
        ("accept",[4,0,0,0,0,0],Ok(5),vec!["inet accept"]),
        ("accept",[50,0,0,named,0,0],Ok(9),vec!["accept"]),
        ("accept",[50,8,0,named,0,0],Err(Pending("accept4 fora do perfil de listener Unix concedido")),vec![]),
        ("accept",[50,0,0,0,0,0],Err(Pending("accept4 fora do perfil de listener Unix concedido")),vec![]),
        // The number is refused before the flags are.
        ("accept",[6,8,0,0,0,0],Ok(-22),vec![]),
        ("accept",[30,8,0,0,0,0],Ok(-22),vec![]),
        ("accept",[3,8,0,0,0,0],Ok(-88),vec![]),
        ("accept",[99,8,0,0,0,0],Ok(-9),vec![]),
        ("peer",[4,16,8,0,0,0],Ok(5),vec!["inet peer"]),
        ("peer",[6,16,8,0,0,0],Ok(0),vec![]),
        ("peer",[6,16,62,0,0,0],Ok(-14),vec![]),
        ("peer",[5,16,8,0,0,0],Ok(-88),vec![]),
        ("peer",[30,16,8,0,0,0],Ok(-88),vec![]),
        ("peer",[99,16,8,0,0,0],Ok(-9),vec![]),
        ("own",[4,16,8,0,0,0],Ok(5),vec!["inet own"]),
        ("own",[5,16,8,0,0,0],Ok(5),vec!["sized [1, 0]"]),
        ("own",[6,16,8,0,0,0],Ok(5),vec!["sized [1, 0]"]),
        ("own",[30,16,8,0,0,0],Ok(5),vec!["sized [1, 0]"]),
        ("own",[3,16,8,0,0,0],Ok(-88),vec![]),
        ("own",[99,16,8,0,0,0],Ok(-9),vec![]),
        ("listen",[4,1,0,0,0,0],Ok(5),vec!["inet listen"]),
        ("listen",[30,1,0,0,0,0],Ok(-22),vec![]),
        ("listen",[6,1,0,0,0,0],Ok(-95),vec![]),
        ("listen",[99,1,0,0,0,0],Ok(-9),vec![]),
    ];
"""


class SocketHolds(unittest.TestCase):
    def test_packet_capacity(self):
        pilot(calls(r"""
    for (option, send) in [(7, true), (8, false)] {
        let get = || {
            MEMORY.lock().unwrap()[8..12].copy_from_slice(&4i32.to_le_bytes());
            assert_eq!(call("get", [5, 1, option, 16, 8, 0]), (Ok(0), vec![], 1));
            i32::from_le_bytes(MEMORY.lock().unwrap()[16..20].try_into().unwrap())
        };
        assert_eq!(get(), 212_992);
        for (request, expected) in [
            (i32::MIN, [2048, 256]), (0, [2048, 256]), (64, [2048, 256]),
            (129, [2048, 258]), (1025, [2050, 2050]),
            (212_992, [425_984, 425_984]), (i32::MAX, [425_984, 425_984])
        ] {
            let before = CAPACITIES.lock().unwrap().len();
            MEMORY.lock().unwrap()[8..12].copy_from_slice(&request.to_le_bytes());
            assert_eq!(call("set", [5, 1, option, 8, 4, 0]),
                       (Ok(0), vec![format!("size {request}")], 1));
            assert_eq!(get(), expected[usize::from(!send)]);
            assert_eq!(&CAPACITIES.lock().unwrap()[before..], &[(send, expected[usize::from(!send)])]);
        }
    }
"""))

    def test_contract(self):
        pilot(calls(CASES + r"""
    for (name,args,result,events) in table {
        MEMORY.lock().unwrap()[8..12].copy_from_slice(&64i32.to_le_bytes());
        let (got,log,_)=call(name,args);
        assert_eq!((got,log),(result,events.iter().map(|e|e.to_string()).collect()),"{name} {args:?}");
    }
    assert_eq!(*CAPACITIES.lock().unwrap(), [(true, 2048)]);
    // Outside an app the same refusals stay pending.
    APP.store(false,Relaxed);
    for (name,args) in [("get",[6,1,17,16,8,0]),("connect",[6,8,12,0,0,0]),("bind",[6,8,12,0,0,0])] {
        assert!(call(name,args).0.is_err(),"{name}");
    }
    // An IP socket without a network is refused as any other number.
    APP.store(true,Relaxed);
    FILES.lock().unwrap().network=None;
    assert_eq!(call("connect",[4,8,12,0,0,0]).0,Ok(-88));
"""))

    def test_holds(self):
        pilot(calls(CASES + r"""
    let mut most=std::collections::BTreeMap::new();
    for (name,args,..) in table {
        MEMORY.lock().unwrap()[8..12].copy_from_slice(&64i32.to_le_bytes());
        let (_,_,holds)=call(name,args);
        let entry=most.entry(name).or_insert(0);*entry=holds.max(*entry);
    }
    println!("FILES per call {most:?}");
    // bind copies the name between its two, accept publishes after its wait.
    let expected=[("accept",2),("bind",2),("connect",1),("get",1),("listen",1),("own",1),("peer",1),("set",1),("shutdown",1)];
    assert_eq!(most,expected.into());
"""))
