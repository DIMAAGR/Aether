"""AET-165. Isolate the handshake and suspend opcode path over real Unix streams."""
import json
import re
import unittest

from .selecao import ROOT, function, pilot


ANDROID = ROOT / "src/subsystems/android"
SOURCE = ANDROID / "binder/context_transport/mod.rs"


def section(source, start, end):
    left = source.index(start)
    return source[left:source.index(end, left)]


def run(body):
    transport = (SOURCE.read_text()
                 + SOURCE.with_name("endpoint.rs").read_text().replace("pub(super) fn ", "fn "))
    observed = "fn supervise_observed(" in transport
    handshake = function(transport, "serve_with_observer" if observed else "serve")
    endpoint = function(transport, "run_endpoint" if observed else "serve_endpoint")
    path = json.dumps(str(ANDROID / "suspend_blocker.rs"))
    # The synthetic endpoint needs no manager, display or process table.
    # Keep both branches of the actual handshake and the original ACL arm.
    interface = section(transport, "type SuspendObserver", "pub(crate) fn supervise(") if observed else ""
    if observed:
        interface += function(transport, "serve_endpoint")
    worker = section(transport, "let workers: Vec<_> = participants", "for worker in workers")
    if observed:
        assert "suspend_watch(index, identity, observer)" in re.sub(r"\s+", " ", worker)
        assert "serve_with_observer(" in worker
    source = r"""
use std::{io::{self,Read,Write},sync::{Arc,Mutex,atomic::{AtomicBool,AtomicUsize,Ordering::SeqCst}},
          os::{fd::{OwnedFd,AsFd,BorrowedFd},unix::net::UnixStream},net::Shutdown};
mod platforms {pub mod idle_sleep {
    use super::super::*;
    pub struct IdleSleepAssertion(bool);
    impl IdleSleepAssertion {
        pub fn acquire()->io::Result<Self>{LIVE.fetch_add(1,SeqCst);Ok(Self(true))}
        pub fn release(&mut self)->io::Result<()>{
            if self.0 { LIVE.fetch_sub(1,SeqCst);self.0=false; }
            Ok(())
        }
    }
    impl Drop for IdleSleepAssertion {fn drop(&mut self){self.release().unwrap()}}
}}
mod android {pub mod display {pub struct PrivateDisplay;}}
mod subsystems {pub mod android {
""" + f"#[path={path}] pub mod suspend_blocker;" + r"""
pub mod binder {
use super::suspend_blocker::{Observation,ObservedBlockers,SuspendBlockers};
use super::super::super::*;
#[derive(Clone,Copy)]
enum FixturePrincipal {SystemServer,SurfaceFlinger,HostedActivity(u8),OtherApp(u8),Other}
struct ProcessIdentity;
impl ProcessIdentity {
    fn of_peer(_:BorrowedFd)->io::Result<Self>{Ok(Self)}
    fn pid(&self)->u32{42}
}
struct Members;
impl Members {
    fn join(&self,_:ProcessIdentity,_:FixturePrincipal)->io::Result<()>{Ok(())}
}
struct Authority{members:Members}
impl Authority {
    fn publish_readiness(&self,_:&Endpoint)->io::Result<()>{Ok(())}
    fn authorize_suspend_blocker(&self,_:FixturePrincipal)->io::Result<()>{
        let n=CHECKS.fetch_add(1,SeqCst);
        if n==DENY.load(SeqCst) {Err(io::ErrorKind::PermissionDenied.into())} else {Ok(())}
    }
}
struct ManagerChannel{socket:UnixStream}
impl ManagerChannel {fn serve(self,f:impl FnOnce()->io::Result<()>)->io::Result<()>{f()}}
struct Endpoint{principal:FixturePrincipal}
impl Endpoint {
    fn new(_:u32,principal:FixturePrincipal,_:Option<[OwnedFd;2]>)->Arc<Self>{Arc::new(Self{principal})}
}
""" + interface + function(transport, "policy_error") + handshake + section(
        transport, "const ACQUIRE_SUSPEND_BLOCKER:", "const DESCRIBE_DISPLAY:"
    ) + section(endpoint, "fn ", "    let netd =") + section(
        endpoint, "    let identity = endpoint.principal;", "    let mut stacks"
    ) + section(endpoint, "    let mut opcode =", "            // The worker obtains") + """
            let code = match opcode[0] {
""" + section(endpoint, "                ACQUIRE_SUSPEND_BLOCKER\n", "                INSTALL =>") + """
                _ => unreachable!()
            };
""" + section(endpoint, "            if !reply(channel.write_all(&[code]))?", "    // EOF or") + """
    result
}
""" + r"""
type Row=(usize,u64,u64,usize,usize,bool,usize);
type Observer<'a>=dyn Fn(usize,u64,Observation)+Sync+'a;
fn execute(index:usize,role:FixturePrincipal,observer:Option<&Observer>,bytes:&[u8],broken:bool)
    ->(io::Result<()>,Vec<u8>){
    let authority=Authority{members:Members};
    let (mut client,server)=UnixStream::pair().unwrap();
    client.write_all(bytes).unwrap();
    client.shutdown(if broken {Shutdown::Both} else {Shutdown::Write}).unwrap();
""" + ("""
    let watch=suspend_watch(index,role,observer);
    let result=serve_with_observer(&authority,server,role,None,None,None,watch);
""" if observed else """
    let result=serve(&authority,server,role,None,None,None);
""") + r"""
    let mut answer=Vec::new();
    if !broken {client.read_to_end(&mut answer).unwrap();}
    (result,answer)
}
pub fn run(){
    use FixturePrincipal::*;
    let rows=Mutex::new(Vec::<Row>::new());
    let observer:&Observer=&|index,seq,s:Observation|{
        rows.lock().unwrap().push((index,seq,s.generation,s.consumers,s.resources,s.closed,LIVE.load(SeqCst)));
    };
""" + body + r"""
    assert_eq!(LIVE.load(SeqCst),0);
}
}}}
static LIVE:AtomicUsize=AtomicUsize::new(0);
static CHECKS:AtomicUsize=AtomicUsize::new(0);
static DENY:AtomicUsize=AtomicUsize::new(usize::MAX);
fn main(){subsystems::android::binder::run()}
"""
    pilot(source)


class SuspendBroker(unittest.TestCase):
    def test_eligibility(self):
        run(r"""
    for (role,input,error) in [(SystemServer,&[][..],false),(SystemServer,&[42],true),
                               (SystemServer,&[0;4],true),(Other,&[42,0,0,0,15,1,8],false)] {
        let (result,reply)=execute(0,role,Some(observer),input,false);
        assert_eq!(result.is_err(),error);
        if matches!(role,Other){assert_eq!(reply,[2])}
    }
    execute(1,SystemServer,None,&[42,0,0,0],false).0.unwrap();
    assert!(rows.lock().unwrap().is_empty());
    for i in [4,1] {
        execute(i,SystemServer,Some(observer),&[42,0,0,0],false).0.unwrap();
    }
    assert_eq!(CHECKS.load(SeqCst),0);
    assert_eq!(*rows.lock().unwrap(),[(5,1,0,0,0,false,0),(5,2,0,0,0,true,0),
                                     (2,1,0,0,0,false,0),(2,2,0,0,0,true,0)]);
""")

    def test_wire_and_policy(self):
        run(r"""
    for sink in [None,Some(observer)] {
        CHECKS.store(0,SeqCst);
        DENY.store(2,SeqCst);
        let input=[42,0,0,0,15,0,17,1,4,15,1,1,15,1,1,15,1,1,17,0,16,1,1,16,1,1,18,0,18,0,15,1,2];
        let (result,reply)=execute(2,SystemServer,sink,&input,false);
        result.unwrap();
        assert_eq!(reply,[5,5,0,0,2,0,0,5,0,0,0]);
        assert_eq!(CHECKS.load(SeqCst),5);
        if sink.is_none(){assert!(rows.lock().unwrap().is_empty())}
    }
    assert_eq!(*rows.lock().unwrap(),[(3,1,0,0,0,false,0),(3,2,1,1,1,false,1),
         (3,3,1,2,1,false,1),(3,4,1,1,1,false,1),(3,5,1,0,0,false,0),
         (3,6,2,1,1,false,1),(3,7,2,0,0,true,0)]);
""")

    def test_broken_reply(self):
        run(r"""
    execute(0,SystemServer,Some(observer),&[42,0,0,0,15,1,9],true).0.unwrap();
    let (result,reply)=execute(1,SystemServer,Some(observer),&[42,0,0,0,15,1,9,15,2,8],false);
    assert_eq!(result.unwrap_err().kind(),io::ErrorKind::UnexpectedEof);
    assert_eq!(reply,[0]);
    assert_eq!(*rows.lock().unwrap(),[(1,1,0,0,0,false,0),(1,2,1,1,1,false,1),
        (1,3,1,0,0,true,0),(2,1,0,0,0,false,0),(2,2,1,1,1,false,1),(2,3,1,0,0,true,0)]);
""")
