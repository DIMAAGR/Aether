"""Exercise the real visual-session protocol with an in-memory peer and synthetic identities."""
from textwrap import dedent
import unittest

from .selecao import ROOT, function, pilot
from .visual_request import LAUNCH_SLOT

SOURCE = ROOT / "src/core/app/activity/visual_request/mod.rs"
DISPATCH = SOURCE.with_name("dispatch.rs")

FIXTURE = r"""
use std::{cell::Cell, io, path::Path, time::Duration, sync::mpsc};
const DENIED:io::ErrorKind=io::ErrorKind::PermissionDenied;
const ID:[u8;16]=[9;16];
#[derive(Default,Clone,Copy,Debug,PartialEq)]
struct Counts {
    owner:usize, stat:usize, roots:usize, dispatch:usize, snapshot:usize, started:usize,
    idle:usize, register:usize, consumed:usize, admitted:usize,
}
thread_local! {static C:Cell<Counts>=Cell::default();static REVOKE:Cell<usize>=Cell::default();}
thread_local! {static CHANGE_ROOTS:Cell<usize>=Cell::default();}
fn note(f:impl FnOnce(&mut Counts)){let mut c=C.get();f(&mut c);C.set(c)}
fn reset(){C.set(Counts::default());REVOKE.set(0)}
struct UnixStream {
    input:io::Cursor<Vec<u8>>, output:Vec<u8>, timeout:Vec<Option<Duration>>, closed:bool,
}
impl UnixStream {
    fn read_exact(&mut self,b:&mut [u8])->io::Result<()>{io::Read::read_exact(&mut self.input,b)}
    fn write_all(&mut self,b:&[u8])->io::Result<()>{self.output.extend(b);Ok(())}
    fn set_read_timeout(&mut self,t:Option<Duration>)->io::Result<()>{self.timeout.push(t);Ok(())}
    fn shutdown(&mut self,_:std::net::Shutdown)->io::Result<()>{self.closed=true;Ok(())}
}
struct File;
struct Metadata;
impl Metadata {
    fn nlink(&self)->u64{u64::from(C.get().stat!=REVOKE.get())}
    fn ino(&self)->u64{8}
}
impl File {fn metadata(&self)->io::Result<Metadata>{note(|c|c.stat+=1);Ok(Metadata)}}
#[derive(Copy,Clone)]
struct App;
impl App {
    fn package(self)->&'static str{"app"}
    fn tag(self)->u64{7}
    fn digest(self)->&'static str{"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}
}
struct Code {app:App,installed:File}
impl Code {
    fn data_inodes(&self,_:&File,_:&Metadata)->io::Result<(u64,u64)>{
        note(|c|c.roots+=1);
        Ok(if C.get().roots==CHANGE_ROOTS.get(){(12,11)}else{(10,11)})
    }
    fn verify_dispatch_target(&self,_:&Path,_:&File,_:&[u8;16])->io::Result<()>{Ok(())}
    fn splits(&self){}
}
struct Record;
impl Record {fn idle(&self){note(|c|c.idle+=1)}}
fn verify_owner(_:&Path,_:&File,id:&[u8;16])->io::Result<()>{assert_eq!(id,&ID);note(|c|c.owner+=1);Ok(())}
fn admit(_:&mut UnixStream,_:&Path,_:&File,_:&[u8;16])->io::Result<()>{note(|c|c.admitted+=1);Ok(())}
struct Grant;
impl Grant {
    fn register(&self,_:&File)->io::Result<Grant>{note(|c|c.register+=1);Ok(Grant)}
    fn consume(self,_:&File,_:App,a:u64,b:u64)->io::Result<()>{assert_eq!((a,b),(10,11));note(|c|c.consumed+=1);Ok(())}
    fn send(&self,f:impl FnOnce()->io::Result<()>)->io::Result<mpsc::Receiver<()>>{
        f()?;note(|c|c.dispatch+=1);let(tx,rx)=mpsc::channel();tx.send(()).unwrap();Ok(rx)
    }
}
struct Decisions {trace:bool,receipt:Grant,dispatch:Grant}
impl Decisions{
    fn cache_decision(&self,_:&File,_:[u8;16],_:&Path,_:Option<&Code>)->io::Result<[u8;2]>{Ok(*b"ok")}
}
struct Hosted<'a>{logs:&'a Path,decisions:&'a Decisions,projection:(),record:Option<&'a Record>}
fn installed_libraries(_:&File,_:&str)->io::Result<()>{Ok(())}
mod app_snapshot {use super::*;
    pub fn create(_:&Path,_:&File,_:(),_:&(),_:())->io::Result<()>{note(|c|c.snapshot+=1);Ok(())}
}
mod reuse {use super::*;
    pub fn measure(_:bool,_:&Path,_:&str,f:impl FnOnce()->io::Result<()>)->io::Result<()>{f()}
}
mod app_worker {use super::*;
    pub struct ManagedWorker;
    impl ManagedWorker {
        pub fn start(_:&mut UnixStream,_:&Hosted,_:&Path,_:&File,_:App,seq:u64,_:bool)->io::Result<Self>{
            assert_eq!(seq,42);note(|c|c.started+=1);Ok(Self)
        }
        pub fn id(&self)->i32{123}
        pub fn supervise(self)->io::Result<()>{Ok(())}
    }
}
#[derive(Debug,PartialEq)]
enum VisualOutcome {Complete,OwnerLost}
mod visual_request {
use super::*;
pub(super) struct VisualRequest {code:Code,generation:[u8;16],interactive:bool}
pub(super) fn plan(interactive:bool)->VisualRequest {
    VisualRequest{code:Code{app:App,installed:File},generation:ID,interactive}
}
"""

PEER = r"""
// A sibling must retain access just like the frozen inline tests.
mod sibling {
    use super::*;
    fn access(){
        let _=VisualRequest::selector;
        let _=VisualRequest::check_dispatch;
        let _=VisualRequest::check_storage;
        let _=VisualRequest::supervise_finish;
    }
}
}
fn peer(host:bool,interactive:bool)->UnixStream {
    let mut input=ID.to_vec();input.extend(App.digest().as_bytes());input.push(interactive as u8);
    if host {for stage in b"CI"{input.extend(ID);input.push(*stage)}}
    input.extend(ID);input.push(if interactive{9}else{5});
    input.extend(ID);
    for n in [42u64,7,8,10,11]{input.extend(n.to_le_bytes())}
    if host {input.extend(ID);input.push(b'J')}
    if interactive {for stage in b"AFD"{input.extend(ID);input.push(*stage);input.extend(123i32.to_le_bytes())}}
    UnixStream{input:io::Cursor::new(input),output:vec![],timeout:vec![],closed:false}
}
fn run(s:&mut UnixStream,host:bool,interactive:bool)->io::Result<VisualOutcome>{
    let root=Path::new(".");
    let decisions=Decisions{trace:false,dispatch:Grant,receipt:Grant};
    let hosted=host.then_some(Hosted{logs:root,decisions:&decisions,projection:(),record:Some(&Record)});
    visual_request::plan(interactive).authorize(s,root,&File,&ID,hosted)
}
use VisualOutcome::*;
"""


# The two shutdowns moved to the platform. visual_retire.py uses a real socket.
RETIRE = r"""
mod platforms {pub mod unix_stream {
    pub fn retire(s:&mut crate::UnixStream){let _=s.shutdown(std::net::Shutdown::Both);}
}}
"""


class VisualDispatch(unittest.TestCase):
    def test_package_generation(self):
        source = SOURCE.read_text()
        field = next(line for line in source.splitlines() if "pub pending:" in line)
        methods = source.split("impl Decisions {", 1)[1].split("\n}", 1)[0]
        methods = methods.replace("pub(super) ", "")
        pilot(LAUNCH_SLOT + r"""
use crate::core::foundation::synchronization::LaunchSlot;
use std::{fs::File, io, path::Path, sync::{Arc, OnceLock}};
const DENIED: io::ErrorKind = io::ErrorKind::PermissionDenied;
struct InstalledCode;
fn identity(_: &File) -> io::Result<[u8; 16]> {Ok([1;16])}
mod reuse {
    use super::*;
    pub fn measure<T>(_:bool,_:&Path,_:&str,f:impl FnOnce()->T)->T {f()}
}
mod package_cache {
    use super::*;
    pub struct Pending(pub Box<dyn FnOnce()->io::Result<[u8;2]>>);
    impl Pending {
        pub fn prepare(self,_:&File,_:[u8;16],_:&Path,_:bool,_:Option<&InstalledCode>)
            ->io::Result<[u8;2]> {(self.0)()}
    }
}
use package_cache::Pending;
#[derive(Clone, Default)]
struct Decisions {
    trace: bool,
    cache: Arc<OnceLock<bool>>,
""" + field + "\n}\nimpl Decisions {" + methods + r"""
}
fn main()->io::Result<()> {
    let volume=File::open(".")?;
    let logs=Path::new(".");
    let unexpected=||Pending(Box::new(||panic!("a second preparation ran")));
    for fail in [true,false] {
        let decisions=Decisions::default();
        let other=decisions.clone();
        decisions.bind_packages(Pending(Box::new(move ||{
            assert_eq!(other.bind_packages(unexpected()).unwrap_err().kind(),DENIED);
            if fail {Err(io::ErrorKind::InvalidData.into())} else {Ok([0,1])}
        })))?;
        assert_eq!(decisions.bind_packages(unexpected()).unwrap_err().kind(),DENIED);
        assert_eq!(decisions.cache_decision(&volume,[0;16],logs,None).unwrap_err().kind(),DENIED);
        let result=decisions.cache_decision(&volume,[1;16],logs,None);
        if fail {
            assert_eq!(result.unwrap_err().kind(),io::ErrorKind::InvalidData);
            assert!(decisions.cache.get().is_none());
        } else {
            assert_eq!(result?,[0,1]);
            assert_eq!(decisions.cache.get(),Some(&true));
        }
        assert_eq!(decisions.bind_packages(unexpected()).unwrap_err().kind(),DENIED);
        assert_eq!(decisions.cache_decision(&volume,[1;16],logs,None).unwrap_err().kind(),DENIED);
    }
    Ok(())
}
""")

    def check_protocol(self, body):
        parent = SOURCE.read_text()
        if DISPATCH.exists():
            code = DISPATCH.read_text()
            module = "mod dispatch {\n" + code + "\n}"
        else:
            start = parent.index("    fn selector(")
            module = "impl VisualRequest {\n" + parent[start:parent.index("\n}", start)+2]
        installed = SOURCE.with_name("code.rs").read_text()
        methods = installed.split("impl InstalledCode {", 1)[1].split("\n}", 1)[0]
        check = function(dedent(methods), "require_data_inodes").removeprefix("pub(super) ")
        check = check.replace("fs::Metadata", "Metadata")
        fixture = FIXTURE.replace("impl Code {", "impl Code {\n" + check)
        pilot(LAUNCH_SLOT + fixture + module + PEER + RETIRE + "\nfn main() {\n" + body + "\n}")
        self.assertTrue("mod dispatch;" in parent)
        self.assertEqual(code.count("fn read_dispatch("), 1)
        self.assertEqual(code.count("self.read_dispatch(channel,"), 4)
        self.assertEqual(code.count("pub(super) fn "), 4)
        self.assertTrue("pub(in super::super) fn authorize(" in code)
        self.assertNotIn("fn authorize(", parent)
        self.assertNotIn("pub(crate)", code)

    def test_storage_changes_before_and_after_consumption(self):
        self.check_protocol(r"""
        for change in [1,2] {
            reset();
            CHANGE_ROOTS.set(change);
            let mut s=peer(true,false);
            assert_eq!(run(&mut s,true,false).unwrap_err().kind(),DENIED);
            assert_eq!(C.get().roots,change);
            assert_eq!(C.get().consumed,change-1);
            assert_eq!(C.get().started,0);
        }
        """)

    def test_receipt_sequence(self):
        self.check_protocol(r"""
        for host in [false,true] {
            reset();
            let mut s=peer(host,false);
            assert_eq!(run(&mut s,host,false).unwrap(),Complete);
            assert_eq!(s.input.position() as usize,s.input.get_ref().len());
            assert_eq!(s.output,[ID.as_slice(),if host {b"\x05okI\x03+".as_slice()} else {b"\x05\x03"}].concat());
            assert_eq!(C.get(),if host {
                Counts{owner:5,stat:6,roots:2,dispatch:1,register:1,consumed:1,
                       admitted:1,snapshot:1,started:1,idle:0}
            } else {Counts{owner:2,stat:2,roots:1,admitted:1,..Counts::default()}});
        }
        """)

    def test_partial_and_revocation(self):
        self.check_protocol(r"""
        for n in 0..205 {
            reset();let mut s=peer(true,false);s.input.get_mut().truncate(n);
            assert_eq!(run(&mut s,true,false).unwrap_err().kind(),io::ErrorKind::UnexpectedEof);
            assert_eq!(s.input.position(),n as u64);assert_eq!(C.get().started,0);
        }
        for (offset,stats) in [(0,0),(16,0),(80,0),(81,0),(97,0),(114,1),(131,2),(132,4),(204,4)] {
            reset();let mut s=peer(true,false);s.input.get_mut()[offset]^=1;
            assert_eq!(run(&mut s,true,false).unwrap_err().kind(),DENIED);
            assert_eq!(C.get().stat,stats);assert_eq!(C.get().started,0);
        }
        for i in 1..=6 {
            reset();REVOKE.set(i);let mut s=peer(true,false);
            assert_eq!(run(&mut s,true,false).unwrap_err().kind(),DENIED);
            let c=C.get();assert_eq!(c.stat,i);assert_eq!(c.started,0);
            assert_eq!(c.snapshot,usize::from(i==6));assert_eq!(c.consumed,usize::from(i>4));
            assert_eq!(c.dispatch,usize::from(i>3));assert_eq!(c.register,usize::from(i>2));
        }
        """)

    def test_owner_finish(self):
        self.check_protocol(r"""
        for host in [true,false] {
            reset();let mut s=peer(host,true);
            assert_eq!(run(&mut s,host,true).unwrap(),Complete);
            assert!(s.output.ends_with(b"AFD"));assert_eq!(C.get().idle,host as usize);
            let t=Some(Duration::from_secs(15));assert_eq!(s.timeout,[None,t,t]);
        }
        for (off,byte,loss) in [(16,b'L',false),(17,122,false),(21,0,false),(37,b'L',true),
                                (38,122,false),(58,b'L',true),(59,122,false)]{
            reset();let mut s=peer(true,true);s.input.get_mut()[205+off]=byte;
            let result=run(&mut s,true,true);
            if loss {assert_eq!(result.unwrap(),OwnerLost);assert!(s.output.ends_with(b"L"))}
            else {assert_eq!(result.unwrap_err().kind(),DENIED)}
            assert_eq!(s.closed,!loss);
        }
        """)
