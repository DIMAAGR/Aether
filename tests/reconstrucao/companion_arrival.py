"""AET-248. Distinguish queue acceptance from a live reader before RUN_ACTIVITY."""
import unittest

from .selecao import ROOT, pilot
from .visual_request import LAUNCH_SLOT


class CompanionArrival(unittest.TestCase):
    def test_producers(self):
        source = (ROOT / "src/core/app/activity/processes/direct.rs").read_text()
        start = source.index("        if !declares", source.index(" fn arrivals("))
        body = source[start:source.index("\n    }", start)]
        pilot(r"""
use std::sync::mpsc::{self, Receiver};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
static CLONES: AtomicUsize = AtomicUsize::new(0);
struct Sender(mpsc::Sender<u8>);
impl Clone for Sender {
    fn clone(&self) -> Self {
        CLONES.fetch_add(1, Relaxed);
        Self(self.0.clone())
    }
}
fn channel() -> (Sender, Receiver<u8>) {
    let (tx, rx) = mpsc::channel();
    (Sender(tx), rx)
}
#[derive(Default)]
struct Others(Option<Sender>);
impl Others {
    fn attach(&mut self, tx: Sender) { self.0 = Some(tx); }
}
struct Launch { others: Option<Others>, companion: Option<Sender> }
impl Launch {
    fn arrivals(&mut self, declares: bool) -> Option<Receiver<u8>> {
        BODY
    }
}
fn main() {
    for (declares, others) in [(false,false), (true,false), (false,true), (true,true)] {
        CLONES.store(0, Relaxed);
        let mut launch = Launch { others: others.then(Others::default), companion: None };
        let rx = launch.arrivals(declares);
        assert_eq!(rx.is_some(), declares || others);
        assert_eq!(launch.companion.is_some(), declares);
        let Some(rx) = rx else { continue };
        if let Some(tx) = launch.companion { tx.0.send(1).unwrap(); }
        if let Some(o) = launch.others { o.0.unwrap().0.send(2).unwrap(); }
        if declares { assert_eq!(rx.try_recv(), Ok(1)); }
        if others { assert_eq!(rx.try_recv(), Ok(2)); }
        assert_eq!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected));
        assert_eq!(CLONES.load(Relaxed), usize::from(declares && others));
    }
}
""".replace("BODY", body.replace("std::sync::mpsc::channel()", "channel()")))

    def test_channels(self):
        source = (ROOT / "src/core/app/activity/processes/companions.rs").read_text()
        grants = source[source.index("pub(super) fn grant_network("):]
        pilot(grants.replace("pub(super) fn", "fn") + r"""
use std::{io::{self, Read, Write}, os::unix::net::UnixStream, os::fd::OwnedFd};
#[derive(Default)]
struct Command {
    sockets: Vec<UnixStream>,
    published: Vec<(&'static str, String)>,
}
impl Command {
    fn env(&mut self, key: &'static str, fd: String) {
        self.published.push((key, fd));
    }
}
mod process {
    use super::*;
    pub fn inherit_private_fd(cmd: &mut Command, fd: OwnedFd) -> usize {
        let mut stream = UnixStream::from(fd);
        stream.set_nonblocking(true).unwrap();
        let mut byte = [0];
        stream.read_exact(&mut byte).unwrap();
        cmd.sockets.push(stream);
        byte[0] as usize
    }
}
mod android { pub mod netd {
    use super::super::*;
    pub fn serve_app(mut s: UnixStream) -> io::Result<()> { s.write_all(&[7]) }
}}
mod visual { pub mod neighbors {
    use super::super::*;
    pub struct CodeServer(pub bool);
    impl CodeServer {
        pub fn serve(&self, mut s: UnixStream) -> io::Result<()> {
            if !self.0 { return Err(io::ErrorKind::ConnectionRefused.into()); }
            s.write_all(&[9])
        }
    }
}}
fn main() {
    use visual::neighbors::CodeServer;
    let mut cmd = Command::default();
    let mut peer = None;
    let error = grant_channel(&mut cmd, "test", |s| {
        peer = Some(s);
        Err(io::ErrorKind::Interrupted.into())
    }).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::Interrupted);
    let mut peer = peer.unwrap();
    peer.set_nonblocking(true).unwrap();
    assert_eq!(peer.read(&mut [0]).unwrap(), 0);
    assert!(cmd.sockets.is_empty() && cmd.published.is_empty());
    grant_network(&mut cmd).unwrap();
    assert_eq!(grant_neighbor_code(&mut cmd, &CodeServer(false)).unwrap_err().kind(),
               io::ErrorKind::ConnectionRefused);
    assert_eq!(cmd.sockets.len(), 1);
    grant_neighbor_code(&mut cmd, &CodeServer(true)).unwrap();
    assert_eq!(cmd.sockets.len(), 2);
    assert_eq!(cmd.published, [("AETHER_APP_NETWORK_FD", "7".into()),
                               ("AETHER_APP_PACKAGES_FD", "9".into())]);
}
""")

    def test_handoff(self):
        source = (ROOT / "src/core/app/activity/processes/companions.rs").read_text()
        transport = (ROOT / "src/subsystems/android/binder/context_transport/mod.rs").read_text()
        start = source.index("        worker.require_live()?")
        body = source[start:source.index("        let pid =", start)]
        declaration = transport[transport.index("pub(crate) enum Arrival"):transport.index(
            "/// Subscribers are local")]
        dispatch = transport[transport.index("        if let Some((app, arrivals))"):
                             transport.index("        let property_workers:")]
        pilot(LAUNCH_SLOT + PROBE.replace("DECLARATION", declaration).replace("HANDOFF", body)
              .replace("DISPATCH", dispatch.replace("std::thread::Builder::new()", "Builder(refuse)")))


PROBE = r"""
use std::{io::{self,Write},os::unix::net::UnixStream,sync::mpsc,time::Duration};
mod policy {pub struct PeerIdentity;}
mod transport {use super::*;DECLARATION}
use transport::Arrival;
const COMPANION_READY_TIMEOUT:Duration=Duration::from_millis(100);
thread_local! {static VERDICTS:std::cell::RefCell<Vec<bool>>=std::cell::RefCell::new(Vec::new());}
fn timed_result<T,E>(label:&str,bytes:u64,run:impl FnOnce()->Result<T,E>)->Result<T,E>{
    assert_eq!((label,bytes),("companion.binder",0));
    let result=run();
    VERDICTS.with_borrow_mut(|v|v.push(result.is_err()));
    result
}
struct Owner {arrivals:mpsc::Sender<Arrival>}
struct Worker(bool);
impl Worker {
    fn require_live(&self)->io::Result<()>{Ok(())}
    fn release_activity(&mut self,f:impl FnOnce(())->io::Result<()>)->io::Result<()>{
        f(())?;self.0=true;Ok(())
    }
}
impl Owner {
    fn run(&self,worker:&mut Worker,server:UnixStream)->io::Result<()>{
        HANDOFF
        Ok(())
    }
}
#[derive(Clone,Copy)]
enum FixturePrincipal {VisualProbe(u8),OtherApp(&'static policy::PeerIdentity)}
impl FixturePrincipal{fn name(&self)->&str{"fixture"}}
fn serve(_: &(),mut channel:UnixStream,role:FixturePrincipal,_:Option<()>,_:Option<()>,_:Option<()>)->io::Result<()>{
    channel.write_all(&[match role {FixturePrincipal::VisualProbe(42)=>1,
                                 FixturePrincipal::OtherApp(_)=>2,_=>panic!()}])
}
struct Builder(bool);
impl Builder{
    fn spawn_scoped<'s,'e:'s>(self,s:&'s std::thread::Scope<'s,'e>,f:impl FnOnce()+Send+'s)
    ->io::Result<std::thread::ScopedJoinHandle<'s,()>>{
        if self.0 {Err(io::ErrorKind::WouldBlock.into())}
        else {std::thread::Builder::new().spawn_scoped(s,f)}
    }
}
fn main(){
    use std::io::Read;
    let (tx,rx)=mpsc::channel();
    let owner=Owner{arrivals:tx};
    let mut worker=Worker(false);
    let (server,mut peer)=UnixStream::pair().unwrap();
    // Keep the receiver alive without starting the reader.
    let result=owner.run(&mut worker,server);
    assert!(!worker.0,"enqueue released a worker without a reader");
    assert_eq!(result.unwrap_err().kind(),io::ErrorKind::TimedOut);
    let authority=();
    for refuse in [true,false] {
        let (sender,receiver)=mpsc::channel();
        let owner=Owner{arrivals:sender};
        let arrivals=Some(receiver);
        let hosted=Some(42);
        std::thread::scope(|scope|{
            DISPATCH
            let (server,mut client)=UnixStream::pair().unwrap();
            let mut worker=Worker(false);
            let result=owner.run(&mut worker,server);
            assert_eq!(worker.0,!refuse);
            if refuse {assert_eq!(result.unwrap_err().kind(),io::ErrorKind::NotConnected)}
            else {
                result.unwrap();
                let mut id=[0];client.read_exact(&mut id).unwrap();assert_eq!(id,[1]);
                let (remote,mut neighbor)=UnixStream::pair().unwrap();
                owner.arrivals.send(Arrival::Neighbor(remote,&policy::PeerIdentity)).unwrap();
                neighbor.read_exact(&mut id).unwrap();assert_eq!(id,[2]);
            }
            drop(owner);
        });
    }
    // Deliver the old request after timeout. It cannot be served.
    let arrivals=Some(rx);let hosted=Some(42);let refuse=false;
    drop(owner);
    std::thread::scope(|scope|{DISPATCH});
    assert_eq!(peer.read(&mut [0]).unwrap(),0);
    assert_eq!(VERDICTS.take(),[true,true,false]);
}
"""
