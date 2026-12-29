"""AET-245. Exercise the Android exception path with a private stderr substitute."""
import unittest

from .common_adapters import ANDROID, AUTHORITY, item
from .selecao import pilot


def helpers(transport):
    return "\n".join(item(transport, name) for name in ("report_refusal", "write_refusal")
                     if "fn " + name + "(" in transport)


class TransportReason(unittest.TestCase):
    def test_reply(self):
        transport = (AUTHORITY / "transport.rs").read_text()
        wire = (ANDROID / "binder/wire.rs").read_text().split("impl Writer {", 1)[1]
        methods = helpers(transport) + item(transport, "service_reply")
        pilot(r"""
#[derive(Default)]
struct Writer { bytes:Vec<u8> }
impl Writer {
""" + item(wire, "i32") + item(wire, "string") + r"""
}
struct Parcel(Vec<u8>);
impl Parcel {
    fn new(bytes:Vec<u8>, offsets:Vec<u64>)->Self { assert!(offsets.is_empty()); Self(bytes) }
}
struct Call<'a>{code:u32,_id:&'a str}
enum Refusal { Exception(i32,String) }
static OUT:std::sync::Mutex<Vec<u8>>=std::sync::Mutex::new(Vec::new());
static FAIL:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
use std::sync::atomic::Ordering::Relaxed;
struct Destination;
impl std::io::Write for Destination {
    fn write(&mut self, b:&[u8])->std::io::Result<usize>{
        if FAIL.load(Relaxed) {return Err(std::io::ErrorKind::BrokenPipe.into())}
        OUT.lock().unwrap().extend_from_slice(b); Ok(b.len())
    }
    fn flush(&mut self)->std::io::Result<()> {Ok(())}
}
macro_rules! eprintln { ($($args:tt)*) => {{
    use std::io::Write as _;
    writeln!(Destination,$($args)*).unwrap();
}} }
mod transport {
    use super::*;
""" + methods.replace("std::io::stderr()", "Destination") + r"""
}
fn main(){
    for (name,label) in [("locale","locale"),("guest\nvalue","unknown")] {
        for failed in [false,true] {
            FAIL.store(failed,Relaxed);
            let call=Call{code:57,_id:"unused"};
            let reply=transport::service_reply(name,&call,|writer|{
                writer.bytes.resize(2048,0x55);
                Err(Refusal::Exception(-3,"x\n🌙".into()))
            });
            assert_eq!(reply.0,[253,255,255,255,4,0,0,0,120,0,10,0,60,216,25,223,0,0,0,0,0,0,0,0]);
            let expected=if failed {String::new()} else {
                format!("level=WARN event=activity.refused service={label} code=57 exception=-3\n")
            };
            assert_eq!(std::mem::take(&mut *OUT.lock().unwrap()),expected.as_bytes());
        }
    }
}
""")

    def test_sources(self):
        source = (AUTHORITY / "transport.rs").read_text()
        self.assertEqual(source.count("eprintln!("), 0)
        self.assertEqual(source.count(".string(&reason)"), 0)
        self.assertEqual(source.count("write_refusal("), 3)
        for field in ("{reason", "{error}", "{error:", "uid={", "node={", "debug_pid={"):
            self.assertNotIn(field, "\n".join(line for line in source.splitlines() if '"' in line))
        self.assertIn("error.kind()", source)
        # Sending a refusal and logging an asynchronous failure are separate duties.
        for service in ("broadcast", "provider", "cover", "alarm", "language"):
            self.assertIn('"' + service + '"', source)

    # Notification dispatch uses one object-aware cursor per transaction.
    def test_reader(self):
        source = (AUTHORITY / "transport.rs").read_text()
        section = source[source.index('notice("draw-rejected"'):]
        fragment = section[section.index("let mut request ="):section.index("let accepted =")]
        codec = (ANDROID / "binder/wire.rs").read_text().split("#[cfg(test)]")[0]
        anchor = "objects: &'a [u64]) -> Self {"
        self.assertEqual(codec.count(anchor), 1)
        codec = codec.replace(anchor, anchor + " super::READS.fetch_add(1,super::Relaxed);")
        pilot(r"""
use std::{io,sync::atomic::{AtomicUsize,Ordering::Relaxed}};
const TYPE_FD:u32=0x6664_2a85;
static READS:AtomicUsize=AtomicUsize::new(0);
static RESULT:AtomicUsize=AtomicUsize::new(0);
mod wire {
""" + codec + r"""
}
use wire::{Reader,Writer};
const ACTIVITY_MANAGER_NODE:u64=1;
const ACTIVITY_MANAGER:&str="test.ActivityManager";
const GET_MIME_TYPE_FILTER_ASYNC:u32=112;
mod processes {pub const FROZEN_BINDER_TRANSACTION_DETECTED:u32=258;}
mod services {pub const SERVICE_DONE_EXECUTING:u32=62;}
fn finish(r:&Reader)->Result<(),()>{r.is_empty().then_some(()).ok_or(())}
fn report_io(_: &str,_:&io::Error){ RESULT.store(9,Relaxed); }
fn notice(event:&str,code:u32){
    assert_eq!((event,code),("frozen-rejected",258)); RESULT.store(8,Relaxed);
}
macro_rules! writeln { ($out:expr,$fmt:literal) => {{
    assert_eq!($fmt,"level=INFO event=activity.frozen-notice");
    RESULT.store(3,Relaxed); Ok::<(),io::Error>(())
}} }
struct Call<'a>{node:u64,code:u32,parcel:&'a[u8],objects:&'a[u64]}
struct Owner{eligible:bool,checks:usize}
impl Owner{
    fn session_notification(&mut self,_:&Call)->bool{self.checks+=1;self.eligible}
    fn service_done(&self,r:&mut Reader)->bool{
        assert_eq!(r.i32().unwrap(),17); RESULT.store(1,Relaxed);true
    }
    fn mime_type(&self,r:&mut Reader)->io::Result<()>{
        assert_eq!(r.i32()?,17); RESULT.store(2,Relaxed);Ok(())
    }
    fn route(&mut self,call:&Call){
""" + fragment + r"""
    }
}
fn main(){
    for (code,length,right,object,admit,expected) in [
        (62,1,true,false,true,1),(112,1,true,false,true,2),
        (258,4,true,false,true,3),(258,3,true,false,true,8),
        (258,5,true,false,true,8),(258,4,true,true,true,8),
        (258,4,false,false,true,8),(112,1,false,false,true,9),
        (258,4,true,false,false,0),(112,1,true,false,false,0),
    ]{
        let mut w=Writer::default();
        w.interface(if right {ACTIVITY_MANAGER} else {"wrong"});
        for _ in 0..length {w.i32(17);}
        let mut owner=Owner{eligible:admit,checks:0};
        owner.route(&Call{node:1,code,parcel:&w.bytes,objects:if object{&[0]}else{&[]}});
        assert_eq!(RESULT.swap(0,Relaxed),expected);
        assert_eq!(owner.checks,1);
        assert_eq!(READS.swap(0,Relaxed),1,"code={code}");
    }
}
""")
