"""AET-245. Verify that private frames never reach reference capture."""
import unittest

from .selecao import ROOT, function, pilot
from .wire_text import HARNESS
from .binder_capture import capture_dependencies


def instrument(source, marker, slot):
    assert source.count(marker) == 1, marker
    return source.replace(marker, marker + f"\n    crate::visit({slot});")


def exercise(case):
    base = ROOT / "src/subsystems/android/binder"
    wire = instrument((base / "wire.rs").read_text(),
                      "fn descriptor(&mut self) -> io::Result<String> {", 2)
    observer = (base / "reference_capture.rs").read_text().split("#[cfg(test)]")[0]
    for slot, marker in [
        (0, "    ) -> Option<u64> {"),
        (1, "pub(super) fn reply(&self, id: u64, status: bool, bytes: &[u8], objects: &[u64]) {"),
        (3, "fn list(objects: &[u64]) -> String {"),
    ]:
        observer = instrument(observer, marker, slot)
    # Run the production decisions from capture through transfer and post.
    # Preceding authorization is out of scope; no actual endpoints are opened.
    domain = (base / "domain/request.rs").read_text()
    caller = (base / "context_transport/endpoint.rs").read_text().split(".send_call(", 1)[1]
    assert "capture: None," in caller.split("},", 1)[0]
    start = domain.index("        if let Some(capture)", domain.index("fn send_call("))
    end = domain.index("        if result.is_ok()", start)
    call = domain[start:end]
    start = domain.index("        if let (Some(capture)", domain.index("fn send_reply("))
    reply = domain[start:domain.index("\n    }", start)]
    # Endpoint locks and delivery are outside the capture allocation budget.
    def meter(section, after):
        before, rest = section.split(after, 1)
        return ("let (_, cost) = measured(|| {\n" + before +
                "}); COST.store(cost.0 + cost.1,Relaxed);\n" + after + rest)

    call = meter(call, "let sender =")
    reply = meter(reply, "let mut policy =")
    dependencies = instrument(capture_dependencies(), "fn digest_hex(digest: &[u8]) -> String {", 4)
    pilot(dependencies + HARNESS.split("const VALUES:")[0] + function(domain, "once") + r"""
use std::sync::{Arc,Weak,Mutex};
use std::io;
static COST:AtomicUsize=AtomicUsize::new(0);
static COUNTS:[AtomicUsize;6]=[const {AtomicUsize::new(0)};6];
fn visit(i:usize){ COUNTS[i].fetch_add(1,Relaxed); }
fn take()->[usize;6]{ std::array::from_fn(|i|COUNTS[i].swap(0,Relaxed)) }
fn emit(_:std::fmt::Arguments<'_>){visit(5)}
macro_rules! writeln {
    ($sink:expr,$($arg:tt)*) => {{
        crate::emit(format_args!($($arg)*));
        std::io::Result::Ok(())
    }}
}
#[derive(Clone,Copy)] enum FixturePrincipal {ActivityProbe,Other}
impl FixturePrincipal{fn name(self)->&'static str{"fixture"}}
mod wire {
""" + wire + "\n}\nmod capture {\n" + observer + r"""
pub fn selected(last:bool)->Box<ReferenceCapture>{
    let value=ReferenceCapture::parse("android.ITest:1").unwrap();
    if last {value.next.store(MAX_CAPTURES,Ordering::Relaxed);}
    Box::new(value)
}
}
mod parcel {pub const ONE_WAY:u32=1; pub const STATUS_CODE:u32=8;}
const FLAT_BINDER_FLAG_ACCEPTS_FDS:u32=1;
struct Parcel {bytes:Vec<u8>, offsets:Vec<u64>, clear:bool, sent:bool}
impl Parcel {
    fn transfer(&mut self,_:&Endpoint,_:i64,_:&Endpoint,
                mut policy:impl FnMut(bool)->io::Result<bool>)->io::Result<()> {
        assert!(!self.sent && policy(false)?);
        self.sent=true;
        Ok(())
    }
}
struct Policy;
impl Policy {
    fn binder_transfer(&mut self,_:FixturePrincipal,_:FixturePrincipal)->io::Result<bool>{Ok(true)}
    fn fd_use(&mut self,_:FixturePrincipal,_:FixturePrincipal)->io::Result<bool>{unreachable!()}
}
struct Caller {tid:i64,transaction:Weak<()>,endpoint:Arc<Endpoint>,capture:Option<u64>}
struct Node {flags:u32}
struct Incoming {code:u32,flags:u32,parcel:Parcel,target:Node,reply:Caller,return_to:Option<Weak<()>>,
                 queued:std::time::Instant}
enum Message { Call(Incoming), Reply{sender:Arc<Endpoint>, destination:Weak<()>, flags:u32, parcel:Parcel} }
struct Endpoint {pid:i32,principal:FixturePrincipal,slot:Mutex<Option<Message>>}
impl Endpoint {
    fn new(pid:i32)->Arc<Self>{
        Arc::new(Self{pid,principal:FixturePrincipal::ActivityProbe,slot:Mutex::new(None)})
    }
    fn offered_object(&self,_:&Parcel,_:usize)->Option<()>{unreachable!()}
    fn post(&self,m:Message)->io::Result<()> {
        assert!(self.slot.lock().unwrap().replace(m).is_none());
        Ok(())
    }
    fn receive(&self)->Message{ self.slot.lock().unwrap().take().unwrap() }
}
struct Trace;
impl Trace{fn tracks_releases(&self)->bool{unreachable!()}}
struct Authority{capture:Option<Box<capture::ReferenceCapture>>,policy:Mutex<Policy>,first_use:Option<Trace>}
mod domain {
use super::*;
use std::io::ErrorKind;
impl Authority {
    pub fn send(&self, mut source:Caller, target:Arc<Endpoint>, flags:u32, mut parcel:Parcel)->io::Result<()> {
        let endpoint=&source.endpoint;
        let code=1;
        let parent:Option<&Caller>=None;
        let node=Node{flags:0};
        let mut policy=self.policy.lock().unwrap();
        let offer:Option<((),usize)>=None;
""" + call + r"""
        let _ = (sender,offer);
        result
    }
    pub fn answer(&self,endpoint:&Arc<Endpoint>,caller:&Caller,mut parcel:Parcel)->io::Result<()>{
        let status_reply=false;
        let allows_files=false;
        let tid=1;
""" + reply + r"""
    }
}
}
const ZERO:[usize;6]=[0;6];
const REQUEST:[usize;6]=[1,0,1,1,1,1];
const REPLY:[usize;6]=[0,1,0,1,1,1];
fn round(owner:&Authority,private:[bool;2],id:Option<u64>,expected:[[usize;6];2]){
    let a=Endpoint::new(1);
    let b=Endpoint::new(2);
    let token=Arc::new(());
    let source=Caller{tid:1,endpoint:a.clone(),transaction:Arc::downgrade(&token),capture:None};
    let mut input=Writer::default();
    input.interface("android.ITest").i32(181);
    let flags=if private[0]{0x20}else{0};
    let request=Parcel{bytes:input.bytes.clone(),offsets:vec![],clear:private[0],sent:false};
    owner.send(source,b.clone(),flags,request).unwrap();
    let cost=COST.swap(0,Relaxed);
    let Message::Call(incoming)=b.receive() else{panic!()};
    assert!(incoming.parcel.sent && incoming.parcel.bytes==input.bytes);
    assert_eq!((incoming.parcel.clear,incoming.flags),(private[0],flags));
    let observed_request=take();
    let response=Parcel{bytes:vec![9,7,5,3],offsets:vec![],clear:private[1],sent:false};
    owner.answer(&b,&incoming.reply,response).unwrap();
    let reply_cost=COST.swap(0,Relaxed);
    let Message::Reply{sender,destination,flags,parcel}=a.receive() else{panic!()};
    assert!(Arc::ptr_eq(&sender,&b) && destination.ptr_eq(&Arc::downgrade(&token)));
    assert!(parcel.sent && parcel.bytes==[9,7,5,3] && parcel.clear==private[1] && flags==0);
    assert_eq!([observed_request,take()],expected);
    assert_eq!(incoming.reply.capture,id);
    assert_eq!(cost>0,expected[0]==REQUEST);
    assert_eq!(reply_cost>0,expected[1]==REPLY);
}
fn owner(last:bool)->Authority{
    Authority{capture:Some(capture::selected(last)),policy:Mutex::new(Policy),first_use:None}
}
fn main(){
""" + case + "\n}")


class BinderClearCapture(unittest.TestCase):
    def test_private_call(self):
        exercise("""
    let broker=owner(false);
    round(&broker,[true,false],None,[ZERO,ZERO]);
    round(&broker,[false,false],Some(1),[REQUEST,REPLY]);
""")

    def test_private_reply(self):
        exercise("""
    let broker=owner(false);
    round(&broker,[false,true],Some(1),[REQUEST,ZERO]);
    round(&broker,[false,false],Some(2),[REQUEST,REPLY]);
""")

    def test_budget(self):
        exercise("""
    let mut broker=owner(true);
    round(&broker,[true,true],None,[ZERO,ZERO]);
    round(&broker,[false,false],Some(512),[REQUEST,REPLY]);
    round(&broker,[false,false],None,[[1,0,0,0,0,0],ZERO]);
    broker.capture=None;
    round(&broker,[false,false],None,[ZERO,ZERO]);
""")
