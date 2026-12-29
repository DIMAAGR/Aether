"""Check the shared boundary as well as each caller, with inert destinations."""
import re
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot

ANDROID = ROOT / "src/subsystems/android"
AUTHORITY = ANDROID / "activity/authority"
APP = ROOT / "src/core/app"
ACTIVITY = APP / "activity"


def item(source, name):
    pattern = (r"^(?P<indent> *)(?:pub(?:\([^)]*\))? )?(?:unsafe )?fn "
               + name + r"\(.*?^(?P=indent)}")
    matches = list(re.finditer(pattern, source, re.M | re.S))
    if len(matches) != 1:
        raise AssertionError((name, len(matches)))
    return matches[0][0]


def refusal_module():
    """Keep the real Android dependency path when the fixture supplies Writer."""
    source = (ANDROID / "binder/refusal.rs").read_text()
    return ("mod android { pub mod binder {\n"
            "pub mod wire {pub(crate) use crate::Writer;}\n"
            "pub mod refusal {\n" + source + "\n}}}\n")


def counted(source, name):
    # Before extraction the control paths still run, but the common count is zero.
    if "fn " + name + "(" not in source:
        return ""
    return item(source, name).replace("{", "{ SHARED.fetch_add(1, Relaxed);", 1)


COUNTERS = FRESH_COUNTER + """
static SHARED: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicUsize = AtomicUsize::new(0);
"""


class CommonAdapters(unittest.TestCase):
    def test_policy_status(self):
        folder = ANDROID / "binder/context_transport"
        client = (folder / "client.rs").read_text()
        codes = (folder / "mod.rs").read_text()
        pilot(COUNTERS + r"""
use std::io::{self,ErrorKind};
struct UnixStream;
struct RemoteContext(u8,bool,u8);
mod binder { use super::*; pub mod client { use super::*;
""" + "\n".join(re.search(r"^const REQUIRE_" + role + r"_POLICY:.*", codes, re.M)[0]
                for role in ("MANAGER", "VERITY")) + counted(client, "policy_status") + r"""
impl RemoteContext {
    fn exchange<T>(&self, message:&[u8], accept:impl FnOnce(&mut UnixStream,u8)->io::Result<T>)->io::Result<T>{
        CALLS.fetch_add(1,Relaxed);
        assert_eq!(message,&[self.2]);
        if self.1 {return Err(ErrorKind::TimedOut.into())}
        accept(&mut UnixStream,self.0)
    }
""" + item(client, "require_manager_policy") + item(client, "require_verity_policy") + r"""
}
}}
fn main(){
    let before=FRESH.load(Relaxed);
    for opcode in [3,23] {
        for fail in [false,true] {
            for code in 0..=255 {
                let context=RemoteContext(code,fail,opcode);
                let answer=if opcode==3 {context.require_manager_policy()} else {context.require_verity_policy()};
                let expected=match (fail,code) {
                    (true,_)=>Some(ErrorKind::TimedOut), (_,0)=>None,
                    (_,2)=>Some(ErrorKind::PermissionDenied), _=>Some(ErrorKind::Other)
                };
                assert_eq!(answer.err().map(|e|e.kind()),expected);
            }
        }
    }
    assert_eq!(CALLS.load(Relaxed),1024);
    assert_eq!(FRESH.load(Relaxed),before);
    assert_eq!(SHARED.load(Relaxed),512);
}
""")

    def test_service_reply(self):
        wire = (ANDROID / "binder/wire.rs").read_text().split("impl Writer {", 1)[1]
        transport = (AUTHORITY / "transport.rs").read_text()
        pilot(COUNTERS + r"""
#[derive(Default)]
struct Writer {bytes:Vec<u8>}
impl Writer {
""" + item(wire, "i32") + item(wire, "string") + r"""
}
struct Parcel(Vec<u8>);
impl Parcel {
    fn new(bytes:Vec<u8>, offsets:Vec<u64>)->Self {assert!(offsets.is_empty());Self(bytes)}
}
struct Call<'a>{code:u32, label:&'a str, partial:usize}
enum Refusal { Exception(i32,String) }
struct Owner;
thread_local!{static LOG:std::cell::RefCell<String>=Default::default()}
// Preserve the preallocated destination, including the final newline.
macro_rules! writeln { ($stream:expr,$($args:tt)*) => { crate::LOG.with(|log| {
    use std::fmt::Write as _;
    std::writeln!(log.borrow_mut(),$($args)*)
}) } }
""" + refusal_module() + r"""
mod transport {
    use super::*;
    use crate::android::binder::refusal::write_refusal;
""" + counted(transport, "service_reply") + r"""
}
mod service {
    use super::*;
    impl Owner {
        fn locales(&mut self,c:&Call,w:&mut Writer)->Result<(),Refusal>{
            assert_eq!(c.label,"locale"); respond(c,w)
        }
        fn ui_mode(&self,c:&Call,w:&mut Writer)->Result<(),Refusal>{
            assert_eq!(c.label,"uimode"); respond(c,w)
        }
""" + item((AUTHORITY / "language.rs").read_text(), "answer_locales") + item(
            (AUTHORITY / "ui_mode.rs").read_text(), "answer_ui_mode") + r"""
    }
}
fn respond(c:&Call,w:&mut Writer)->Result<(),Refusal>{
    CALLS.fetch_add(1,Relaxed);
    assert_eq!(w.bytes,[0;4]);
    if c.partial==0 {w.i32(97);return Ok(())}
    w.bytes.resize(c.partial,0x7b);
    Err(Refusal::Exception(if c.label=="locale"{-1}else{-3},"🌙".into()))
}
fn main(){
    let mut owner=Owner;
    let mut fresh=0;
    for label in ["locale","uimode"] {
        for partial in [0,12,65536] {
            LOG.with(|log| {let mut value=log.borrow_mut();value.clear();value.reserve(200)});
            let c=Call{code:43,label,partial};
            let before=FRESH.load(Relaxed);
            let bytes=if label=="locale"{owner.answer_locales(&c)}else{owner.answer_ui_mode(&c)}.0;
            fresh+=FRESH.load(Relaxed)-before;
            if partial==0 {
                assert_eq!(bytes,[0,0,0,0,97,0,0,0]);
                LOG.with(|log| assert!(log.borrow().is_empty()));
            }else{
                let low=if label=="locale"{255}else{253};
                assert_eq!(bytes,[low,255,255,255,2,0,0,0,0x3c,0xd8,0x19,0xdf,0,0,0,0,0,0,0,0]);
                assert!(bytes.capacity()<=64);
                LOG.with(|log|assert_eq!(*log.borrow(),
                    format!("level=WARN event=activity.refused service={label} code=43 exception={}\n",
                            if label=="locale" {-1} else {-3})));
            }
        }
    }
    assert_eq!(CALLS.load(Relaxed),6);
    eprint!("fresh={fresh} shared={}\n",SHARED.load(Relaxed));
    assert_eq!(fresh,12); // per service one success, two short-error and three large-error allocations
    assert_eq!(SHARED.load(Relaxed),6);
}
""")

    def test_probe_invocation(self):
        worker = (APP / "worker/mod.rs").read_text()
        pilot(COUNTERS + r"""
use std::io::{self,Write};
#[derive(Debug,PartialEq,Clone,Copy)] pub struct Strategy(u8);
#[derive(Debug,PartialEq)]
enum Profile { Tls,Original,LinuxWorker{tls:Strategy,trace:bool} }
struct Invocation<'a>{argv:&'a [&'a str],env:&'a [&'a str],stack_pages:usize,cwd:&'a str}
unsafe fn probe_impl(bytes:&[u8], profile:Profile, resolve:impl FnOnce(&str)->io::Result<Option<Vec<u8>>>,
    invocation:Invocation<'_>, out:&mut impl Write)->Result<i64,Box<dyn std::error::Error>>{
    CALLS.fetch_add(1,Relaxed);
    let expected=match bytes[0]{
      0=>Profile::Tls,1=>Profile::Original,i=>Profile::LinuxWorker{tls:Strategy(9),trace:i==3}
    };
    assert_eq!(profile,expected);
    assert_eq!(invocation.argv,["aether-entry","🌙"]);
    assert_eq!(invocation.env,["A=1"]);
    assert_eq!((invocation.stack_pages,invocation.cwd),(4,"/"));
    assert_eq!(resolve("/x")?,None);
    out.write_all(bytes)?;
    Ok(42)
}
""" + counted(worker, "probe_entry") + "\n".join(item(worker, name) for name in (
            "probe", "measure_original_prefix", "bootstrap_worker")) + r"""
fn main(){
    let mut resolves=0;
    for i in 0..4 {
        for fail in [false,true] {
            let mut out=[99u8];
            let mut sink=&mut out[..];
            let resolve=|s:&str| {resolves+=1; assert_eq!(s,"/x");
                if fail {Err(io::Error::from(io::ErrorKind::PermissionDenied))} else {Ok(None)}};
            let before=FRESH.load(Relaxed);
            // SAFETY: the only admission target above checks inert values and returns.
            let result=unsafe{match i{
                0=>probe(&[i],resolve,"🌙","A=1",&mut sink),
                1=>measure_original_prefix(&[i],resolve,"🌙","A=1",&mut sink),
                _=>bootstrap_worker(&[i],resolve,"🌙","A=1",&mut sink,Strategy(9),i==3)
            }};
            if fail {
                assert_eq!(result.unwrap_err().downcast_ref::<io::Error>().unwrap().kind(),io::ErrorKind::PermissionDenied);
                assert_eq!(out,[99]);
            }else{
                assert_eq!(FRESH.load(Relaxed),before);
                assert_eq!(result.unwrap(),42);
                assert_eq!(out,[i]);
            }
        }
    }
    assert_eq!(resolves,8);
    assert_eq!(CALLS.load(Relaxed),8);
    assert_eq!(SHARED.load(Relaxed),8);
}
""")

    def test_control_byte(self):
        worker = (ACTIVITY / "app_worker.rs").read_text()
        neighbor = (ACTIVITY / "visual/neighbors/connection.rs").read_text()
        pilot(COUNTERS + r"""
use std::io::{self,ErrorKind,Read};
struct UnixStream {data:&'static[u8], first:Option<ErrorKind>}
impl Read for UnixStream {
    fn read(&mut self,out:&mut [u8])->io::Result<usize>{
        assert_eq!(out.len(),1);
        CALLS.fetch_add(1,Relaxed);
        if let Some(kind)=self.first.take(){return Err(kind.into())}
        self.data.read(out)
    }
}
""" + counted((ACTIVITY / "mod.rs").read_text(), "expect_control_byte") + r"""
mod app_worker {use super::*;
""" + re.search(r"^const RUN_ACTIVITY:.*", worker, re.M)[0] + item(worker, "wait_for_activity") + r"""
}
mod visual {use super::*;pub mod neighbors {use super::*;mod connection {use super::*;
""" + item(neighbor, "expect") + r"""
}
pub(crate) fn check(s:&mut UnixStream)->io::Result<()>{connection::expect(s,b'Z')}
}}
fn main(){
    let before=FRESH.load(Relaxed);
    for (worker,good,bad) in [(true,b"R!",b"Z!"),(false,b"Z!",b"R!")]{
        for (data,first,result,left) in [
            (&good[..],None,None,&b"!"[..]),
            (good,Some(ErrorKind::Interrupted),None,b"!"),
            (good,Some(ErrorKind::TimedOut),Some(ErrorKind::TimedOut),good),
            (bad,None,Some(ErrorKind::InvalidData),b"!"),
            (b"",None,Some(ErrorKind::UnexpectedEof),b"")
        ]{
            let mut s=UnixStream{data,first};
            let actual=if worker {app_worker::wait_for_activity(&mut s)}else{visual::neighbors::check(&mut s)};
            assert_eq!(actual.err().map(|e|e.kind()),result);
            assert_eq!(s.data,left);
        }
    }
    assert_eq!(CALLS.load(Relaxed),12);
    assert_eq!(FRESH.load(Relaxed),before);
    assert_eq!(SHARED.load(Relaxed),10);
}
""")
