"""Retire private channels whose other end closed one direction and kept the rest.

Real Unix pairs and the production owners. A duplicate stays open throughout,
so closing one descriptor can never pass for the end of the socket."""
import unittest

from .selecao import ROOT, function
from .constant_modules import pilot
from .unix_retire import host


ANDROID = ROOT / "src/subsystems/android"
ACTIVITY = ROOT / "src/core/app/activity"
TESTS = "\n#[cfg(test)]\nmod tests"

HARNESS = r"""
mod harness {
use std::{io::{self,Read,Write},net::Shutdown,os::unix::net::UnixStream,sync::mpsc,
          time::{Duration,Instant}};
pub const LIMIT:Duration=Duration::from_secs(2);
pub fn pair()->(UnixStream,UnixStream){
    let (own,peer)=UnixStream::pair().unwrap();
    peer.set_read_timeout(Some(LIMIT)).unwrap();(own,peer)
}
pub fn until(what:&str,done:impl Fn()->bool){
    let end=Instant::now()+LIMIT;
    while !done(){assert!(Instant::now()<end,"{what}");std::thread::sleep(Duration::from_millis(2));}
}
/// The peer drains what was accepted and must then see the end.
pub fn ends(mut peer:&UnixStream)->Vec<u8>{
    let mut bytes=Vec::new();
    peer.read_to_end(&mut bytes).expect("the peer still waits for the end");bytes
}
pub fn silent(mut own:&UnixStream){assert!(own.write_all(b"late").is_err(),"a duplicate still writes");}
/// A writer that is already asleep in a full buffer when the owner cancels.
pub fn asleep(own:&UnixStream)->mpsc::Receiver<io::Result<()>>{
    let mut own=own.try_clone().unwrap();
    let (tell,told)=mpsc::channel();
    std::thread::spawn(move||{let _=tell.send(own.write_all(&vec![7;4<<20]));});
    std::thread::sleep(Duration::from_millis(50));
    assert!(told.try_recv().is_err(),"the writer did not block");
    told
}
pub fn woken(told:mpsc::Receiver<io::Result<()>>){
    assert!(told.recv_timeout(LIMIT).expect("the writer is still asleep").is_err());
}
pub fn half(peer:&UnixStream){peer.shutdown(Shutdown::Write).unwrap();}
}
"""


# The accesses of a principal are proved in channel_owners. Only its type is here.
PRINCIPAL = """
mod broker { pub mod policy {
#[derive(Clone,Copy)] pub struct FixturePrincipal;
impl FixturePrincipal{fn context(self)->&'static str{unreachable!()}}
pub mod access {
use super::FixturePrincipal;
"""


def production(path):
    return path.read_text().split(TESTS)[0]


def between(text, start, end):
    at = text.index(start)
    return text[at:text.index(end, at)]


def method(text, name):
    at = text.index("    fn " + name + "(")
    return text[at:text.index("\n    }\n", at) + 7]


def bridge(body):
    pilot(host() + HARNESS + "mod bridge {\n" + production(ANDROID / "activity/authority/file_bridge.rs")
          + "use crate::harness::*;\npub fn run(){\n" + body + "\n}}\nfn main(){bridge::run()}")


class PrivateChannels(unittest.TestCase):
    def test_file_end(self):
        # The worker is over, and the session keeps the object for its result.
        bridge(r"""
    for bytes in [&[][..],&[0,0,0,1,0,0,0,9,1][..]] {
        let (bridge,client)=FileBridge::start(File::create("staged").unwrap(),16).unwrap();
        let mut client=UnixStream::from(OwnedFd::from(client));
        client.set_read_timeout(Some(LIMIT)).unwrap();
        client.write_all(bytes).unwrap();half(&client);
        until("worker",||bridge.is_closed());
        assert!(ends(&client).is_empty());silent(&bridge.server);
    }
""")

    def test_file_drop(self):
        # Acknowledgements that nobody reads hold the worker in write.
        bridge(r"""
    unsafe extern "C" {fn setsockopt(fd:i32,level:i32,name:i32,value:*const i32,size:u32)->i32;}
    use std::os::fd::AsRawFd;
    let (bridge,client)=FileBridge::start(File::create("staged").unwrap(),16).unwrap();
    let size=256i32;
    // SAFETY: SO_SNDBUF of Darwin reads one live integer.
    assert_eq!(unsafe{setsockopt(bridge.server.as_raw_fd(),0xffff,0x1001,&size,4)},0);
    let client=UnixStream::from(OwnedFd::from(client));
    client.set_nonblocking(true).unwrap();
    let mut quiet=0;
    while quiet<50 {
        let frame=[FSYNC.to_be_bytes(),[0;4]].concat();
        match (&client).write(&frame) {
            Ok(n)=>{assert_eq!(n,8);quiet=0}
            Err(e)=>{assert_eq!(e.kind(),io::ErrorKind::WouldBlock);quiet+=1;std::thread::sleep(std::time::Duration::from_millis(5))}
        }
    }
    half(&client);
    let worker=bridge.closed.clone();
    drop(bridge);
    until("the worker outlived its session",||Arc::strong_count(&worker)==1);
""")

    def test_pages(self):
        from .linux_words import WORDS

        source = production(ANDROID / "web/mod.rs").replace("pub(crate) mod provider;", "")
        polls = """pub mod fd_events{
    pub struct Interest<'a>{pub fd:std::os::fd::BorrowedFd<'a>,pub read:bool,pub write:bool}
    pub struct Ready{pub read:bool,pub hangup:bool,pub error:bool}
    pub fn poll_one(_:Interest<'_>,_:Option<std::time::Duration>)->std::io::Result<Ready>{unreachable!()}
}
"""
        pilot(WORDS + host().replace("mod platforms {", "mod platforms {" + polls, 1) + HARNESS + "mod web {\n" + source + r"""
use crate::harness::*;
pub fn run(){
    let (own,window)=pair();
    let mut pages=Pages::new(own);
    pages.attach(9,true).unwrap();
    for _ in 0..8 {
        pages.send(&Piece{kind:4,page:1,request:1,more:false,text:"x".repeat(PIECE)}).unwrap();
    }
    let backlog=pages.backlog.clone();
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(backlog.load(Ordering::Relaxed)>PIECE);
    half(&window);
    assert_eq!(pages.end(),Some(9));
    until("the writer kept the queue",||backlog.load(Ordering::Relaxed)==0);
    until("the writer outlived the pages",||Arc::strong_count(&backlog)==2);
    assert!(ends(&window).len()<8*PIECE);silent(&pages.stream);
    assert_eq!(pages.end(),None);
}}
fn main(){web::run()}
""")

    def test_bridge(self):
        end = method((ANDROID / "binder/bridge/lifecycle.rs").read_text(), "end")
        pilot(host() + HARNESS + r"""
use std::{io::{self,ErrorKind,Read,Write},net::Shutdown,os::unix::net::UnixStream,
          sync::atomic::{AtomicBool,Ordering}};
use harness::*;
struct Bridge{streams:Vec<UnixStream>,stop:(UnixStream,UnixStream),ended:AtomicBool}
impl Bridge {
""" + end + r"""
}
fn main(){
    let (streams,peers):(Vec<_>,Vec<_>)=(0..7).map(|_|pair()).unzip();
    let bridge=Bridge{streams,stop:pair(),ended:AtomicBool::new(false)};
    let kept:Vec<_>=bridge.streams.iter().map(|s|s.try_clone().unwrap()).collect();
    half(&peers[2]);half(&peers[6]);
    let writer=asleep(&bridge.streams[2]);
    bridge.end(Ok(()));
    woken(writer);
    for (own,peer) in kept.iter().zip(&peers) {silent(own);ends(peer);}
    assert_eq!((&bridge.stop.1).read(&mut [0]).unwrap(),0);
    bridge.end(Err(io::Error::other("second")));
}
""")

    def test_policy(self):
        text = (ANDROID / "binder/policy/access.rs").read_text()
        body = (between(text, "use std::{", "    pub(in super::super) fn context_manager")
                + between(text, "    fn query(", "/// Check the property access"))
        pilot(host() + HARNESS + PRINCIPAL + body + r"""
use crate::harness::*;
pub fn run(){
    // An answer that never comes, and one that the protocol does not have.
    for answer in [None,Some(9u8)] {
        let (own,mut peer)=pair();
        let mut policy=Policy::new(own).unwrap();
        let long="x".repeat(1024);
        assert_eq!(policy.query(format_args!("{long}")).unwrap_err().kind(),ErrorKind::InvalidInput);
        match answer {Some(code)=>peer.write_all(&[1,code]).unwrap(),None=>peer.write_all(&[1]).unwrap()}
        half(&peer);
        assert!(policy.query(format_args!("one")).unwrap());
        let kind=policy.query(format_args!("two")).unwrap_err().kind();
        assert_eq!(kind,if answer.is_some(){ErrorKind::InvalidData}else{ErrorKind::UnexpectedEof});
        assert_eq!(policy.query(format_args!("three")).unwrap_err().kind(),ErrorKind::NotConnected);
        assert_eq!(ends(&peer),b"\x03\0one\x03\0two");
        silent(&policy.channel);
    }
}}}}
fn main(){broker::policy::access::run()}
""")

    def test_audio(self):
        text = (ACTIVITY / "binder_domain/direct/mod.rs").read_text()
        guard = between(text, "            struct StopAudio(", "            let mut provider = None;")
        pilot(host() + HARNESS + "use std::os::unix::net::UnixStream;\nuse harness::*;\n" + guard + r"""
fn main(){
    // Each side alone, then both: neither may depend on the other.
    for closed in [[true,false],[false,true],[true,true]] {
        let ((audio,a),(media,m))=(pair(),pair());
        let stop=StopAudio([audio.try_clone().unwrap(),media.try_clone().unwrap()]);
        for (peer,close) in [&a,&m].into_iter().zip(closed) {if close {half(peer)}}
        let writers=[asleep(&audio),asleep(&media)];
        drop(stop);
        for writer in writers {woken(writer);}
        for (own,peer) in [(&audio,&a),(&media,&m)] {silent(own);ends(peer);}
    }
}
""")

    def test_neighbors(self):
        base = ACTIVITY / "visual/neighbors"
        leave = between((base / "connection.rs").read_text(), "    pub(super) fn leave(", "    /// Bring `other` here")
        drop = between((base / "mod.rs").read_text(), "impl Drop for Neighbors {", TESTS)
        pilot(host() + HARNESS + r"""
use platforms::unix_stream;
use std::{net::Shutdown,os::unix::net::UnixStream,sync::{Arc,Mutex,MutexGuard,mpsc::Sender}};
use harness::*;
#[derive(Default)]
struct State{arrivals:Option<Sender<()>>,channels:Vec<(u64,UnixStream)>}
#[derive(Default)]
struct Shared{state:Mutex<State>}
struct Neighbors{shared:Arc<Shared>,stop:Option<UnixStream>,door:Option<std::thread::JoinHandle<()>>}
impl Shared {
    fn state(&self)->MutexGuard<'_,State>{self.state.lock().unwrap()}
""" + leave.replace("pub(super) ", "") + "}\n" + drop + r"""
fn main(){
    let shared=Arc::new(Shared::default());
    let (stop,stopped)=pair();
    let (arrivals,arrived)=std::sync::mpsc::channel();
    let watch=shared.clone();
    let door=std::thread::spawn(move||{
        assert_eq!(std::io::Read::read(&mut &stopped,&mut [0]).unwrap(),0);
        assert!(watch.state().channels.is_empty());
    });
    let ends_of:Vec<_>=(1..=3).map(|entry|{
        let (own,peer)=pair();
        shared.state().channels.push((entry,own.try_clone().unwrap()));
        half(&peer);(own,peer)
    }).collect();
    shared.state().arrivals=Some(arrivals);
    let owner=Neighbors{shared:shared.clone(),stop:Some(stop),door:Some(door)};
    shared.leave(99);assert_eq!(shared.state().channels.len(),3);
    shared.leave(2);
    silent(&ends_of[1].0);ends(&ends_of[1].1);
    assert_eq!(shared.state().channels.iter().map(|c|c.0).collect::<Vec<_>>(),[1,3]);
    let writer=asleep(&ends_of[0].0);
    drop(owner);
    woken(writer);
    for at in [0,2] {silent(&ends_of[at].0);ends(&ends_of[at].1);}
    assert!(arrived.recv().is_err());
}
""")

    def test_readiness(self):
        # One request per socket, and both descriptors close with this scope.
        endpoint = (ANDROID / "binder/context_transport/endpoint.rs").read_text()
        scope = between(endpoint, "    let revoke = property.socket", "\n}\n\npub(super) fn serve_endpoint(")
        readiness = (ANDROID / "properties/readiness.rs").read_text()
        serve = "\n".join(function(readiness, n) for n in ["number", "matches_text", "serve_readiness"])
        pilot(host() + HARNESS + r"""
use std::{io::{self,Read,Write},net::Shutdown,os::unix::net::UnixStream,time::Duration};
use harness::*;
const SETPROP2:u32=0x0002_0001;const NAME:&str="servicemanager.ready";
const ERROR_INVALID_CMD:u32=1;const ERROR_PERMISSION_DENIED:u32=2;const ERROR_SET_FAILED:u32=3;
""" + serve + r"""
struct ManagerChannel{socket:UnixStream}
impl ManagerChannel{fn serve(self,f:impl FnOnce()->io::Result<()>)->io::Result<()>{serve_readiness(self.socket,f)}}
struct Authority;struct Display;
impl Authority{fn publish_readiness(&self,_:&())->io::Result<()>{Ok(())}}
struct Joined;impl Joined{fn is_some(&self)->bool{true}}
fn serve_endpoint(_:&Authority,_:&(),_:(),_:Display,_:bool)->io::Result<()>{
    std::thread::sleep(Duration::from_millis(50));Ok(())
}
fn run(property:ManagerChannel)->io::Result<()>{
    let (authority,endpoint,channel,display,membership)=(&Authority,(),(),Display,Joined);
""" + scope + r"""
}
fn main(){
    let mut request=SETPROP2.to_le_bytes().to_vec();
    for value in [NAME,"true"] {request.extend((value.len() as u32).to_le_bytes());request.extend(value.as_bytes());}
    for (size,close,answer) in [(0,false,0),(6,false,0),(6,true,0),(request.len(),false,4),(request.len(),true,4)] {
        let (own,mut peer)=pair();
        peer.write_all(&request[..size]).unwrap();
        if close {half(&peer);}
        let start=std::time::Instant::now();
        let result=run(ManagerChannel{socket:own});
        assert!(start.elapsed()<LIMIT,"the publisher kept its own limit");
        assert_eq!(result.is_ok(),size!=6);
        assert_eq!(ends(&peer),vec![0;answer]);
    }
}
""")
