"""AET-248. Distinguish queue acceptance from a live reader before RUN_ACTIVITY."""
import unittest

from .selecao import ROOT, pilot
from .visual_request import LAUNCH_SLOT


class CompanionArrival(unittest.TestCase):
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
